// Copyright 2026 Internet2
// SPDX-License-Identifier: Apache-2.0

//! Build a catalog snapshot from live federation metadata.
//!
//! Runs as a CLI locally and as a scheduled Lambda when `AWS_LAMBDA_RUNTIME_API` is
//! set; configuration comes from flags or the matching `CATALOG_*` environment
//! variables in both cases.

mod budget;
mod enrich;
mod fetch;
mod filter_report;
mod health;
mod logo_box;
mod logos;
mod ofac;
mod sector;
mod sharing;

use std::io::BufReader;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use catalog_core::build::Builder;
use catalog_core::curation::CurationFile;
use catalog_core::federations::{parse_edugain_federations, EDUGAIN_FEDERATIONS_URL};
use catalog_core::import_filter::REPORT_INDEX_URL;
use catalog_core::model::{Snapshot, Source};
use catalog_core::ofac::{CONSOLIDATED_URL, SDN_URL};
use catalog_core::SNAPSHOT_SCHEMA_VERSION;
use catalog_store::Location;
use clap::Parser;

use crate::budget::Deadline;

pub const INCOMMON_AGGREGATE_URL: &str = "https://mdq.incommon.org/entities";
pub const EDUGAIN_AGGREGATE_URL: &str = "https://mds.edugain.org/edugain-v2.xml";

#[derive(Parser, Debug, Clone)]
#[command(version, about)]
struct Args {
    /// Where to write the snapshot: a path, s3://bucket/key.
    #[arg(long, env = "CATALOG_OUT", default_value = "data/catalog.json.gz")]
    out: String,

    /// Directory for downloaded aggregates; re-runs use conditional GETs.
    #[arg(long, env = "CATALOG_CACHE_DIR")]
    cache_dir: Option<PathBuf>,

    #[arg(long, env = "CATALOG_INCOMMON_URL", default_value = INCOMMON_AGGREGATE_URL)]
    incommon_url: String,

    #[arg(long, env = "CATALOG_EDUGAIN_URL", default_value = EDUGAIN_AGGREGATE_URL)]
    edugain_url: String,

    #[arg(long, env = "CATALOG_FEDERATIONS_URL", default_value = EDUGAIN_FEDERATIONS_URL)]
    federations_url: String,

    /// Skip the eduGAIN aggregate (InCommon view only).
    #[arg(long, env = "CATALOG_SKIP_EDUGAIN")]
    skip_edugain: bool,

    /// The index of InCommon's import filter logs, which say why eduGAIN services
    /// are out of its import.
    #[arg(long, env = "CATALOG_FILTER_REPORT_INDEX", default_value = REPORT_INDEX_URL)]
    filter_report_index: String,

    /// Skip InCommon's import filter report.
    #[arg(long, env = "CATALOG_SKIP_FILTER_REPORT")]
    skip_filter_report: bool,

    /// OFAC's SDN list (XML), compared with each provider's name and domains.
    #[arg(long, env = "CATALOG_OFAC_SDN_URL", default_value = SDN_URL)]
    ofac_sdn_url: String,

    /// OFAC's consolidated non-SDN list (XML).
    #[arg(long, env = "CATALOG_OFAC_CONSOLIDATED_URL", default_value = CONSOLIDATED_URL)]
    ofac_consolidated_url: String,

    /// Skip OFAC's sanctions lists.
    #[arg(long, env = "CATALOG_SKIP_OFAC")]
    skip_ofac: bool,

    /// Optional editorial overlay (JSON), as a path, s3:// or https:// URI.
    #[arg(long, env = "CATALOG_CURATION")]
    curation: Option<String>,

    /// Verify aggregate signatures with `xmlsec1` against this InCommon signing cert (PEM).
    #[arg(long, env = "CATALOG_INCOMMON_CERT")]
    incommon_cert: Option<PathBuf>,

    /// Verify the eduGAIN aggregate signature against this cert (PEM).
    #[arg(long, env = "CATALOG_EDUGAIN_CERT")]
    edugain_cert: Option<PathBuf>,

    /// Publish even if an aggregate's validUntil has passed.
    #[arg(long, env = "CATALOG_ALLOW_EXPIRED")]
    allow_expired: bool,

    /// Skip logo checks and website lookups.
    #[arg(long, env = "CATALOG_SKIP_LOGOS")]
    skip_logos: bool,

    /// Where the logo cache lives (default: `logo-cache.json` beside `--out`).
    #[arg(long, env = "CATALOG_LOGO_CACHE")]
    logo_cache: Option<String>,

    /// Most metadata logo URLs to check per run.
    #[arg(long, env = "CATALOG_LOGO_MAX_CHECKS", default_value_t = 4000)]
    logo_max_checks: usize,

    /// Most websites to look up per run (each is one page fetch and one Claude call).
    #[arg(long, env = "CATALOG_LOGO_MAX_LOOKUPS", default_value_t = 300)]
    logo_max_lookups: usize,

    /// Skip checking that services still answer.
    #[arg(long, env = "CATALOG_SKIP_HEALTH")]
    skip_health: bool,

    /// Most login hosts and pages to check per run (one request each).
    #[arg(long, env = "CATALOG_HEALTH_MAX_CHECKS", default_value_t = 4000)]
    health_max_checks: usize,

    /// Where check results are kept (default: `health-cache.json` beside `--out`).
    #[arg(long, env = "CATALOG_HEALTH_CACHE")]
    health_cache: Option<String>,

    /// Generated summaries and keywords: `auto` (batch, or at once when 25 or fewer
    /// need writing), `batch`, `sync`, or `off`.
    #[arg(long, env = "CATALOG_ENRICH_MODE", default_value = "auto")]
    enrich_mode: String,

    /// Most entries to send to Claude per run.
    #[arg(long, env = "CATALOG_ENRICH_MAX", default_value_t = 10_000)]
    enrich_max: usize,

    /// Where generated summaries are kept (default: `summary-cache.json` beside `--out`).
    #[arg(long, env = "CATALOG_ENRICH_CACHE")]
    enrich_cache: Option<String>,

    /// Collect this Message Batches ID as if this cache had submitted it: for a batch
    /// whose submit reached the API but whose reply never came back.
    #[arg(long, env = "CATALOG_ENRICH_ADOPT_BATCH")]
    enrich_adopt_batch: Option<String>,

    /// Most multilateral/bilateral requests to send to Claude per run (a tenant
    /// cluster is one); 0 turns them off.
    #[arg(long, env = "CATALOG_SHARING_MAX", default_value_t = 400)]
    sharing_max: usize,

    /// Where sharing labels are kept (default: `sharing-cache.json` beside `--out`).
    #[arg(long, env = "CATALOG_SHARING_CACHE")]
    sharing_cache: Option<String>,

    /// Most organizations to ask Claude for a sector per run; 0 turns it off.
    #[arg(long, env = "CATALOG_SECTOR_MAX", default_value_t = 400)]
    sector_max: usize,

    /// Where sector labels are kept (default: `sector-cache.json` beside `--out`).
    #[arg(long, env = "CATALOG_SECTOR_CACHE")]
    sector_cache: Option<String>,

    /// Stop starting Claude requests and website lookups so the run ends within this
    /// many seconds (two minutes are kept back to finish). Under Lambda the function's
    /// own timeout sets this.
    #[arg(long, env = "CATALOG_TIME_LIMIT_SECS")]
    time_limit_secs: Option<u64>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    if std::env::var_os("AWS_LAMBDA_RUNTIME_API").is_some() {
        // Scheduled invocation: the event payload carries nothing we need.
        let args = Args::parse_from(["catalog-ingest"]);
        return lambda_runtime::run(lambda_runtime::service_fn(
            move |event: lambda_runtime::LambdaEvent<serde_json::Value>| {
                let args = args.clone();
                let deadline = Deadline::lambda(event.context.deadline());
                async move {
                    let summary = run(args, deadline).await.map_err(|e| format!("{e:#}"))?;
                    Ok::<_, lambda_runtime::Error>(summary)
                }
            },
        ))
        .await
        .map_err(|e| anyhow::anyhow!(e));
    }

    let args = Args::parse();
    let deadline = args
        .time_limit_secs
        .map_or_else(Deadline::none, |s| Deadline::after(Duration::from_secs(s)));
    let summary = run(args, deadline).await?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

/// The steps that call out share the run's time: summaries may use a quarter of what
/// is left when they start, sharing labels a third, sectors half, health checks half,
/// and logos the rest, so a large backlog in one step cannot starve the steps after it.
async fn run(args: Args, deadline: Deadline) -> Result<serde_json::Value> {
    let cache = args
        .cache_dir
        .clone()
        .unwrap_or_else(|| std::env::temp_dir().join("federation-service-catalog"));
    tokio::fs::create_dir_all(&cache).await?;
    let http = fetch::client()?;
    let mut warnings = Vec::new();

    let federations = match fetch::small(&http, &args.federations_url).await {
        Ok(b) => parse_edugain_federations(&b).context("parsing eduGAIN federation list")?,
        Err(e) => {
            warnings.push(format!(
                "eduGAIN federation list unavailable; registrars are shown unnamed: {e:#}"
            ));
            Vec::new()
        }
    };

    let curation = match &args.curation {
        Some(uri) => {
            let blob = Location::parse(uri)?
                .read(None)
                .await?
                .context("curation file missing")?;
            Some(CurationFile::from_json(&blob.bytes).context("parsing curation file")?)
        }
        None => None,
    };

    let mut sources: Vec<(Source, &str, Option<&PathBuf>)> = vec![(
        Source::Incommon,
        &args.incommon_url,
        args.incommon_cert.as_ref(),
    )];
    if !args.skip_edugain {
        sources.push((
            Source::Edugain,
            &args.edugain_url,
            args.edugain_cert.as_ref(),
        ));
    }

    let mut builder = Builder::new();
    let mut infos = Vec::new();
    for (source, url, cert) in sources {
        let file = cache.join(format!("{source:?}.xml").to_lowercase());
        let mut info = fetch::aggregate(&http, url, &file).await?;
        if let Some(cert) = cert {
            fetch::verify_signature(&file, cert)
                .await
                .with_context(|| format!("signature verification failed for {url}"))?;
            info.signature_verified = true;
        }
        let path = file.clone();
        let (b, info) = tokio::task::spawn_blocking(move || -> Result<_> {
            let reader = BufReader::with_capacity(1 << 20, std::fs::File::open(&path)?);
            builder.add_aggregate(source, reader, &mut info)?;
            Ok((builder, info))
        })
        .await??;
        builder = b;
        check_valid_until(&info.valid_until, url, args.allow_expired, &mut warnings)?;
        tracing::info!(
            ?source,
            entities = info.entities,
            sps = info.service_providers,
            "parsed"
        );
        infos.push(info);
    }

    let (mut services, idp_counts) = builder.finish(&federations, curation.as_ref());

    // Without eduGAIN's aggregate no service is `edugain-only`, so there is nothing
    // for the report to explain.
    let import_filter_report = if args.skip_filter_report || args.skip_edugain {
        None
    } else {
        filter_report::attach(
            &http,
            &args.filter_report_index,
            filter_report::TIME_LIMIT,
            &mut services,
            &mut warnings,
        )
        .await
    };

    // Matches are possible until the curation overlay confirms or dismisses them.
    let ofac_report = if args.skip_ofac {
        None
    } else {
        ofac::attach(
            &http,
            ofac::Options {
                sdn: &args.ofac_sdn_url,
                consolidated: &args.ofac_consolidated_url,
                cache: &cache,
                time_limit: ofac::TIME_LIMIT,
            },
            &mut services,
            curation.as_ref().map_or(&[], |c| c.ofac.as_slice()),
            &mut warnings,
        )
        .await
    };

    let enrich_mode = enrich::Mode::parse(&args.enrich_mode);
    let enrich_report = if enrich_mode == enrich::Mode::Off {
        None
    } else {
        let cache = args
            .enrich_cache
            .clone()
            .unwrap_or_else(|| sibling(&args.out, "summary-cache.json"));
        let claude = catalog_claude::Claude::from_env(
            "CATALOG_ENRICH_MODEL",
            "CATALOG_ENRICH_EFFORT",
            std::time::Duration::from_secs(60),
        )
        .await?;
        let report = enrich::enrich(
            &mut services,
            &federations,
            enrich::Options {
                cache: Location::parse(&cache)?,
                claude,
                mode: enrich_mode,
                max: args.enrich_max,
                adopt_batch: args.enrich_adopt_batch.clone(),
                deadline: deadline.share(0.25),
            },
        )
        .await?;
        tracing::info!(?report, "summaries");
        stopped_for_time("summaries", report.stopped_for_time);
        if let Some(why) = &report.skipped_reason {
            warnings.push(format!(
                "{} services are waiting for a generated summary: {why}",
                report.waiting
            ));
        }
        if let Some(e) = &report.batch_error {
            warnings.push(format!("summary batch: {e}"));
        }
        Some(report)
    };

    let sharing_report = if args.sharing_max == 0 {
        None
    } else {
        let cache = args
            .sharing_cache
            .clone()
            .unwrap_or_else(|| sibling(&args.out, "sharing-cache.json"));
        let claude = catalog_claude::Claude::from_env(
            "CATALOG_SHARING_MODEL",
            "CATALOG_SHARING_EFFORT",
            std::time::Duration::from_secs(60),
        )
        .await?;
        let report = sharing::classify(
            &mut services,
            &federations,
            sharing::Options {
                cache: Location::parse(&cache)?,
                claude,
                max: args.sharing_max,
                deadline: deadline.share(1.0 / 3.0),
            },
        )
        .await?;
        tracing::info!(?report, "sharing");
        stopped_for_time("sharing", report.stopped_for_time);
        if let Some(why) = &report.skipped_reason {
            warnings.push(format!(
                "{} multilateral/bilateral requests are waiting: {why}",
                report.waiting
            ));
        }
        Some(report)
    };

    let sector_report = if args.sector_max == 0 {
        None
    } else {
        let cache = args
            .sector_cache
            .clone()
            .unwrap_or_else(|| sibling(&args.out, "sector-cache.json"));
        let claude = catalog_claude::Claude::from_env(
            "CATALOG_SECTOR_MODEL",
            "CATALOG_SECTOR_EFFORT",
            std::time::Duration::from_secs(60),
        )
        .await?;
        let report = sector::classify(
            &mut services,
            &federations,
            sector::Options {
                cache: Location::parse(&cache)?,
                claude,
                max: args.sector_max,
                deadline: deadline.share(0.5),
            },
        )
        .await?;
        tracing::info!(?report, "sectors");
        stopped_for_time("sectors", report.stopped_for_time);
        if let Some(why) = &report.skipped_reason {
            warnings.push(format!(
                "{} organizations are waiting for a sector: {why}",
                report.waiting
            ));
        }
        Some(report)
    };

    let health_report = if args.skip_health {
        None
    } else {
        let cache = args
            .health_cache
            .clone()
            .unwrap_or_else(|| sibling(&args.out, "health-cache.json"));
        // Checks are an addition to the catalog, so a failure here (an unreadable or
        // unwritable cache) is a warning: services are then listed as unchecked.
        match health::check(
            &mut services,
            health::Options {
                cache: Location::parse(&cache)?,
                max_checks: args.health_max_checks,
                deadline: deadline.share(0.5),
                canary: Some(args.incommon_url.clone()),
            },
        )
        .await
        {
            Ok(report) => {
                tracing::info!(?report, "health");
                stopped_for_time("health", report.stopped_for_time);
                if report.skipped_network_down > 0 {
                    warnings.push(format!(
                        "health checks stopped: hosts in a row could not be reached, and neither could InCommon's metadata; {} wait for the next run",
                        report.skipped_network_down
                    ));
                }
                Some(report)
            }
            Err(e) => {
                warnings.push(format!(
                    "health checks failed; services are listed as unchecked: {e:#}"
                ));
                None
            }
        }
    };

    let logo_report = if args.skip_logos {
        None
    } else {
        let cache = args
            .logo_cache
            .clone()
            .unwrap_or_else(|| sibling(&args.out, "logo-cache.json"));
        // Choosing among a page's candidate images is a small, well-specified task.
        let claude = catalog_claude::Claude::from_env(
            "CATALOG_LOGO_MODEL",
            "CATALOG_LOGO_EFFORT",
            std::time::Duration::from_secs(60),
        )
        .await?;
        let report = logos::enrich(
            &mut services,
            logos::Options {
                cache: Location::parse(&cache)?,
                max_checks: args.logo_max_checks,
                max_lookups: args.logo_max_lookups,
                claude,
                deadline,
                canary: Some(args.incommon_url.clone()),
            },
        )
        .await?;
        tracing::info!(?report, "logos");
        stopped_for_time("logos", report.stopped_for_time);
        if report.sites_skipped_network_down > 0 {
            warnings.push(format!(
                "website logo lookups stopped: sites in a row could not be reached, and neither could InCommon's metadata; {} sites wait for the next run",
                report.sites_skipped_network_down
            ));
        }
        if let Some(why) = &report.lookup_skipped_reason {
            warnings.push(format!(
                "{} services have no working logo; website lookup skipped: {why}",
                report.services_without_working_logo
            ));
        }
        Some(report)
    };
    let snapshot = Snapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        generated_at: catalog_core::time::rfc3339_secs(catalog_core::time::Timestamp::now()),
        generator: format!("catalog-ingest {}", env!("CARGO_PKG_VERSION")),
        sources: infos,
        federations,
        services,
        idp_counts,
        import_filter_report,
        ofac: ofac_report,
        warnings,
    };

    let bytes = catalog_store::encode(&snapshot)?;
    let size = bytes.len();
    Location::parse(&args.out)?
        .write(bytes, "application/json")
        .await?;
    tracing::info!(out = %args.out, bytes = size, services = snapshot.services.len(), "snapshot written");

    Ok(serde_json::json!({
        "out": args.out,
        "bytes": size,
        "services": snapshot.services.len(),
        "federations": snapshot.federations.len(),
        "sources": snapshot.sources,
        "import_filter_report": snapshot.import_filter_report,
        "ofac": snapshot.ofac,
        "warnings": snapshot.warnings,
        "health": health_report,
        "logos": logo_report,
        "summaries": enrich_report,
        "sharing": sharing_report,
        "sectors": sector_report,
    }))
}

/// `data/catalog.json.gz` → `data/<name>`; `s3://b/k/catalog.json.gz` → `s3://b/k/<name>`.
fn sibling(out: &str, name: &str) -> String {
    match out.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{name}"),
        None => name.to_owned(),
    }
}

/// An expired aggregate is one a conforming SAML consumer would refuse; publishing a
/// catalog built from it would advertise stale state as current.
fn check_valid_until(
    valid_until: &Option<String>,
    url: &str,
    allow: bool,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let Some(v) = valid_until else {
        warnings.push(format!("{url} has no validUntil"));
        return Ok(());
    };
    let t = catalog_core::time::parse_rfc3339(v).with_context(|| format!("bad validUntil {v}"))?;
    if t < catalog_core::time::Timestamp::now() {
        let msg = format!("{url} expired at {v}");
        if !allow {
            bail!("{msg}; refusing to publish (use --allow-expired to override)");
        }
        warnings.push(msg);
    }
    Ok(())
}

/// A step that ran out of time is normal while a backlog is being worked off, so it
/// is logged rather than published as a snapshot warning.
fn stopped_for_time(step: &str, n: usize) {
    if n > 0 {
        tracing::warn!(
            step,
            not_started = n,
            "out of time for this run; the rest waits for the next"
        );
    }
}
