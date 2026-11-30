# Changelog

All notable changes to InCatalog are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html) as CONTRIBUTING.md
§ Versioning describes. The API embeds this file when it is built and serves it at
`/v1/releases`, and the site shows the notes for the running version, so a release's
section must be written before it is cut.

## [Unreleased]

## [0.5.3] - 2026-11-30

### Changed

- **Dates and times use `jiff`, not `chrono`.** RustSec marked `chrono` unmaintained
  (RUSTSEC-2026-0543, no fixed version), which failed the weekly security audit. Every
  time InCatalog handles is UTC, so `jiff` 1.0.3 is built without its time zone
  database. Nothing changes for users, API clients or operators: the snapshot, the
  API and the caches keep the same `2026-11-30T12:34:56Z` format, and caches written
  by earlier versions still read, so no logo, health or summary is checked again
  because of this. (#98)
- **Dependency updates.** `resvg` and `usvg` 0.49.0 → 0.50.0 with `svgtypes` 0.16.1 →
  0.16.2 (#97); `anyhow` 1.0.104 → 1.0.105, `aws-sigv4` 1.6.5 → 1.6.6, `clap` and
  `clap_derive` 4.6.7 → 4.6.9, and `syn` 3.0.9 → 3.0.10 (#96). Nothing changes for
  users, API clients or operators: logo measuring doesn't use the bounding-box
  methods `resvg` 0.50 changed.

### Security

- **`url` 2.5.8 → 2.5.9** (with `form_urlencoded` 1.2.2 → 1.2.3) fixes
  RUSTSEC-2026-0592, a stack overflow in `Url::origin()` on nested `blob:` URLs. (#96)

## [0.5.2] - 2026-11-20

### Changed

- **Dependency updates.** `flate2` 1.1.10 → 1.1.11 (fixes in its gzip reader and
  sync flushes) and `aws-sigv4` 1.6.4 → 1.6.5, which brings `aws-smithy-runtime-api`
  1.19.2 → 1.22.0 and `aws-smithy-types` 1.9.1 → 1.9.4. Nothing changes for users,
  API clients or operators: InCatalog gzips its snapshot in memory, which those
  flate2 fixes don't touch. (#93)

## [0.5.1] - 2026-11-10

### Changed

- **Plain wording for loading and missing pages.** The site said "descending…"
  while it loaded and "Lost in the underworld" at an unknown address, left over from
  the app's working name. It now says "loading…", and "No page at this address",
  with a link back to the catalog. (#89)

## [0.5.0] - 2026-11-02

### Changed

- **Old object versions in the data bucket now expire after 7 days.** Every ingest
  rewrites the snapshot and caches, and every old version was kept: on 2026-11-02 the
  bucket held 131 noncurrent versions, 318 MB of its 334 MB. Versioning stays on, and
  the 3 newest old versions of each object are kept whatever their age. Leftover
  delete markers and incomplete uploads are cleared too. Operators: `tofu apply`
  adds only `aws_s3_bucket_lifecycle_configuration.data`. Rerun
  `make state-bucket` to give the OpenTofu state bucket the same rule, which keeps
  the 20 newest old versions of the state instead. (#82)
- **A login host whose name doesn't exist (NXDOMAIN) is now dead on that check,**
  not after 3 failures over 72 hours. DNS gives that answer from anywhere, so
  waiting added nothing. One answer still makes the host alive again. A name with no
  address keeps the 3-failure rule, as do refused connections and certificate
  failures. In the API, these hosts' `failure` is now `nxdomain`, and `dns` means
  the name has no address. Of the 1,127 hosts that 0.4.5 expected to read dead in
  about four days, the NXDOMAIN ones will do so after their next check, within about
  a day of deploying; those with no address still take the four days. (#83)

## [0.4.5] - 2026-11-01

### Changed

- **New dependency: `hickory-resolver` 0.26** (MIT or Apache-2.0) in `catalog-ingest`,
  which now resolves names itself rather than through getaddrinfo. It reads
  `/etc/resolv.conf` and `/etc/hosts`, and asks for IPv4 and IPv6 addresses, as
  getaddrinfo did. Fully qualified names are asked as given, so no search domain is
  tried first.

### Removed

- **The retry after an OS error in a lookup, and `lookups_retried`** in the health
  and logo reports (0.4.4). Every retried lookup failed again, and each one held a
  lookup slot for 1.25 seconds.

### Fixed

- **Login hosts whose names no longer exist now count toward dead.** In Lambda,
  glibc reported a name that doesn't exist as a system error, "Device or resource
  busy (os error 16)", so those hosts read as a passing DNS glitch and their
  services stayed unknown. The 0.4.4 retry showed it isn't a glitch: on 2026-11-02
  all 1,127 such hosts failed it on every try, and 148 of 150 sampled were NXDOMAIN
  or had no address in public DNS. Health checks and logo lookups now resolve names
  with Hickory DNS, against the servers in `/etc/resolv.conf`, and read the answer:
  NXDOMAIN and "no address" are evidence, as "name not known" always was; timeouts
  and server failures (SERVFAIL, REFUSED) are not. A host is dead after 3 such
  failures in a row spanning at least 72 hours, and failing hosts are rechecked about
  daily, so expect most of those 1,127 hosts to read dead in about four days. A
  service is dead only when every login host it lists is. (#79)

## [0.4.4] - 2026-11-01

### Fixed

- **The DNS lookup retry described under 0.4.3 is now in the build.** The 0.4.3
  release commit undid #70's code by mistake, so 0.4.3 shipped with that entry in its
  notes but without the retry or the `lookups_retried` counts. This puts both back.
  (#75)

## [0.4.3] - 2026-11-01

### Fixed

- **Fewer login hosts are left unknown by a failed DNS lookup.** In Lambda about 1
  lookup in 11 still failed with "Device or resource busy (os error 16)", spread
  evenly through every 0.4.2 run: 1,172 login hosts in the health cache read unknown
  for a day because of it. That error means the system resolver gave up without an
  answer, so such a lookup is now tried again after 0.25 and 1 seconds. The
  resolver's own answers ("not known", "temporary failure") are not retried. Health
  checks and logo lookups share the resolver, and both reports gain
  `lookups_retried`, how many lookups the run tried again. (#70)
  **Not in the 0.4.3 build:** its release commit undid this change by mistake. It
  shipped in 0.4.4.

## [0.4.2] - 2026-11-01

### Fixed

- **Health checks no longer run out of file descriptors after about 1,000 hosts.**
  The client that checks hosts and logos kept an idle connection open to every host
  for 90 seconds. Lambda allows 1,024 open files, so after about 1,000 hosts every
  DNS lookup failed with "Device or resource busy (os error 16)". The canary failed
  the same way, so the breaker tripped. Each 0.4.0 and 0.4.1 run in AWS checked
  about 1,000–1,650 hosts and skipped the rest, and recorded the lookups that ran out
  as temporary DNS failures (not evidence, so no service was marked dead for them).
  The client now keeps no idle connections. (#67)
- **A brief outage no longer skips the rest of a run's checks.** When the canary
  failed to answer once, every check started in the next 30 seconds was skipped, and
  a skip takes no time, so that drained the run. Now checks wait, and the canary is
  asked again every 30 seconds. Only an outage longer than 90 seconds stops the run's
  health checks and logo lookups. Each time the canary doesn't answer, the ingest log
  says why. (#67)

## [0.4.1] - 2026-11-01

### Fixed

- **A run of dead hosts no longer stops a run's health checks or logo lookups.** After
  12 hosts in a row couldn't be reached, the health step and the website logo lookups
  took the network to be down and skipped everything left in the run.
  Checks went in name order, so one organization's retired hosts came in a row: on
  2026-11-01 that skipped 2,683 of the first 0.4.0 run's 4,000 health checks. Now the
  breaker first asks InCommon's metadata URL, which answered earlier in the run, and
  carries on if it answers. When it doesn't, the step waits for it to answer again,
  asked at most every 30 seconds, rather than stopping for the rest of the run. Health
  checks also run in a random order, login hosts first. The warnings now say the
  metadata URL was unreachable too. (#63)
- **`make backfill` waits for the health checks too.** It stopped when summaries,
  sharing labels, sectors and logos were done, with up to 12,805 health checks still
  waiting. It now counts the checks over the run's cap, out of time, or skipped for
  the network, as the README says. (#63)
- **A long badge no longer runs past its card's edge.** Badges never wrapped, so one
  wider than the card, such as "On OFAC's consolidated list, confirmed 2026-11-01",
  crossed the card's border. A badge now wraps onto a second line when it is wider than
  the card, with rounded corners, and stays on one line otherwise. (#64)

## [0.4.0] - 2026-11-01

### Added

- **InCommon's logotype, "powered by Internet2".** The InCommon lockup floats,
  centered, at the bottom of every page, with the footer (the snapshot line and the
  version) beneath it, and links to incommon.org. It is orange on the light theme and
  white on the dark one, self-hosted in `web/brand/` with its source. Once the page
  scrolls, the lockup shrinks into the left of the footer's navy bar, white in either
  theme, so the floater is only as tall as the bar; it grows back at the top. The logotypes
  are Internet2's trademarks, used with permission and not licensed with the code
  (`NOTICE`). (#57, #58)
- **An "Access through your institution" button on a service's page.** It shows only on
  a service that is multilateral, alive, not filtered out of InCommon's eduGAIN
  import, and has no OFAC match, possible or confirmed; anything else gets none. For a
  service in InCommon's metadata, including the eduGAIN services InCommon imports, it
  opens InCommon Wayfinder with the service's entityID and its own discovery response
  endpoint, so the user picks their institution there and Wayfinder sends them to the
  service's login. A service Wayfinder can't take goes to its `init:RequestInitiator`
  login handler, and a service with neither to its information or organization URL,
  labelled as the site. Every URL comes from the signed metadata and must be `https:`
  on the default port with a public host. The button is SeamlessAccess's, with its
  wording, blue and open-door logomark, self-hosted in `web/brand/` and, like the
  InCommon logotypes, not licensed with the code (`NOTICE`). Ingest now keeps
  each RequestInitiator and DiscoveryResponse endpoint (`request_initiators`,
  `discovery_responses`), and the service detail carries `login`: its `target`
  (`route` and `url`) and the conditions that hid it (`blocked_by`). (#55, #56)
- **A key to the cards' markings.** Results and provider pages show a key floating in
  the lower right of the cards. It lists only the markings on the cards shown
  (unreachable, filtered by InCommon, OFAC confirmed, possible OFAC match), each with a
  sample drawn by the cards' own styles and a link to the About page. It collapses to
  a "Key" button, the browser remembers the choice, and it starts collapsed on narrow
  screens. (#55)
- **US sanctions (OFAC).** A new `ofac` grouping, kind `sanctions`, lists the
  countries under OFAC's country-wide programs (Cuba, Iran, North Korea), from OFAC's
  own FAQ, rechecked every 90 days; "sanctioned countries" reads as it. Ingest also
  compares each provider's organization name and domains with the entities on OFAC's
  SDN and consolidated lists. Every match is `possible` until the curation overlay
  confirms or dismisses it (`ofac` in the overlay); individuals are never compared. The
  API filters with `ofac=possible,confirmed`, services carry their matches as `ofac`,
  results carry the strongest, and `/v1/meta` names both lists with their dates. On the
  site, a confirmed match's card is near-black with an amber hazard-striped edge, a
  possible match gets a quiet ⚠ badge, and the service page shows what matched and
  links OFAC's own search. It is a pointer to OFAC's lists, not sanctions screening.
  Ingest settings: `--ofac-sdn-url` and `--ofac-consolidated-url`
  (`CATALOG_OFAC_SDN_URL`, `CATALOG_OFAC_CONSOLIDATED_URL`) point at other copies of
  the lists, and `--skip-ofac` (`CATALOG_SKIP_OFAC`) leaves them out. (#54)
- **Whether a service still answers.** Ingest checks each service's login hosts for
  their name, a connection and a valid certificate, and its information,
  organization and privacy pages for 404s, spread over runs. Each service gets a
  `status`: `alive`, `dead` (every login host failed 3 checks in a row over at least
  72 hours), or `unknown`, with each host's latest check and any broken pages
  (`health`). Results carry `status` and `unreachable_since`, a `status` facet counts
  them, and `/v1/meta` counts `by_status`. On the site, an unreachable service's card
  has a zebra-striped ring and a dated badge, a Reachability facet filters on it, and
  "dead services" or "broken links" read as `status=dead`. The checks are kept in
  `health-cache.json` beside the snapshot, so the deployed ingest role may now read and
  write `snapshots/health-cache.json` (a `tofu apply`). Ingest settings:
  `--health-max-checks` (`CATALOG_HEALTH_MAX_CHECKS`, default 4,000 per run),
  `--health-cache` (`CATALOG_HEALTH_CACHE`) and `--skip-health`
  (`CATALOG_SKIP_HEALTH`). (#52)
- **Why InCommon filtered a service out of its eduGAIN import.** Ingest reads InCommon's
  newest import filter report and attaches each failed check, with InCommon's message,
  to the `edugain-only` services it names (`import_filter` on the service). The API
  filters on the policy rule with `filter_reason`, results carry `filter_reasons`, and
  `/v1/meta` names the report used. On the site these services have a red outline and
  a "Filtered by InCommon" badge, a facet lists the reasons, and the service page shows
  each check and links the report. "Services filtered by InCommon" now reads as
  `availability=edugain-only`. A missing or stale report is a snapshot warning, not a
  failed run. Ingest settings: `--filter-report-index` (`CATALOG_FILTER_REPORT_INDEX`)
  points at another report index, and `--skip-filter-report`
  (`CATALOG_SKIP_FILTER_REPORT`) leaves it out. (#51)

### Changed

- **Logos fill their tiles, centered, with a small even margin.** Ingest measures
  where each logo's artwork sits in its image, as it looks on the site's white tile,
  and the site crops away built-in margins and centers the artwork in 9% of margin.
  An SVG is drawn as a browser draws it, so a padded `viewBox` or artwork pinned to
  one side by `preserveAspectRatio` is found where it lands. A logo with a square
  mark beside or above its words (a shield, then the name) shows the mark alone. A
  logo opaque to its edges fills the tile. Among a service's metadata logos, one whose
  artwork fills the square tile now wins over a larger wide banner, and the website
  lookup prefers a square mark. The box is stored, not a cropped image: logos still
  load from their own URLs. SVG is drawn with no fonts and nothing fetched or read
  beyond the downloaded bytes, and a raster over 4,096 pixels on a side isn't
  decoded. Logos (`logos[].box`, `discovered_logo.box`), service summaries
  (`logo_box`) and the service detail (`logo`) carry the box. Every cached
  working logo is fetched once more to be measured. New dependencies: `image` and
  `resvg`, both MIT or Apache-2.0. (#58)
- **The deployed catalog reads a curation overlay.** `curation/curation.json` is now
  committed and `infra/opentofu` uploads it beside the snapshot. Its first decision
  confirms the one possible OFAC match: China Unicom's 5G campus network service in
  CARSI, whose metadata names China United Network Communications Group Co.Ltd, on
  OFAC's NS-CMIC list. The note says that listing restricts the company's securities,
  not buying its services (OFAC FAQ 905). (#59)
- **The OpenTofu stack is in `infra/opentofu`,** renamed from `infra/terraform`. The
  Makefile, README, workflows and `infra/state-bucket.sh` follow. A working copy
  needs `make init` again, and any script of your own that names the old path needs
  changing. Nothing changes in AWS: the backend settings and state key are the
  same. (#50)
- **Building needs Rust 1.88** (`rust-version`, up from 1.85), for the `image`
  crate. (#58)
- **`/v1/services` leaves out dead services by default.** `status` defaults to
  `alive,unknown`; pass `status=dead` or `status=all` to include them. Nothing drops out
  at rollout: a service is `unknown`, and shown, until checks over several days find
  it dead. (#52)

### Fixed

- **A slow download outside the time budget can't use up an ingest run.** Reading
  InCommon's import filter report now stops after 60 seconds, and OFAC's lists after
  90, with a warning, so a slow server can't hold the 15-minute run past the point
  where caches are saved and the snapshot is written. (#54)
- **A plural search word no longer matches longer words through its singular.**
  "physics" was cut to "physic" and matched as a word beginning, so "physics journals"
  found the New England Journal of Medicine through "physicians". The word as typed
  still matches the start of a word, and its singular now matches only that whole
  word: "journals" still finds "journal" and "clinics" finds "clinic". A word ending
  in "-ies" now gives its real singular, so "libraries" finds "library" and no longer
  "librarians". Provider search matches the same way. (#41)

## [0.3.0] - 2026-10-30

### Added

- `make backfill` runs ingest in AWS until nothing is waiting, one run at a time and
  never overlapping the scheduled run, for working off a backlog in hours rather than
  days. (#33)
- **Regions by their common names.** The Middle East, Central and Eastern Europe, the
  Balkans, the Western Balkans, Scandinavia, the Baltic states, the Pacific Islands,
  the Horn of Africa, the Sahel, and the Maghreb, each from one cited source with a
  note on what it includes, and SAARC as a dated grouping. Asia-Pacific moves to
  this new `common` region kind, since UN M49 does not define it. "Pacific Islands"
  now means Melanesia, Micronesia, and Polynesia rather than all of Oceania. (#34)
- `/v1/regions` gives each UN M49 sub-region its `parent`, so the regions form one
  tree under the five continents. (#34)

### Changed

- Infrastructure is applied with OpenTofu 1.12.5 instead of Terraform, as
  `.opentofu-version` pins; `make init` and everything after it refuse any other
  version. The first `tofu apply` takes over the state, so `terraform` must not be run
  against it again. (#35)

### Fixed

- **Every region can be found in the Region filter.** It listed regions, groupings,
  and research networks together, ranked by service count, and dropped any with no
  services. So the first eight were the OECD, NATO, the G20, the G7, Five Eyes, APEC,
  the Americas, and Northern America. South America, Southern Asia, and Central Asia
  were behind "more", and Central America, the Caribbean, Middle Africa, Melanesia,
  Micronesia, and Polynesia were missing. Region is now the UN M49 tree, every region
  shown with its count even when that is 0, then the common names. Political
  groupings and research networks have their own Grouping filter. (#34)
- **"+ N more" in the filters works.** Every filter list showed all of its values from
  the start, because the list's style overrode `hidden`, so the button revealed
  nothing. Each list now shows eight and the button the rest. (#36)
- The "Requested attribute" filter lists every attribute services request (215
  today), not only the 40 most requested. (#36)
- The federations page links every policy and MRPS document a federation publishes,
  not just the first. DFN-AAI's and RedIRIS's separate SP and IdP terms were hidden. (#36)
- "West Asian", "Southern African", "Polynesian", and similar spellings now read as
  their regions, and "South Asia" says that M49's Southern Asia includes Iran. (#34)
- Ingest in AWS can save its sharing and sector caches. It had no S3 access to them,
  so every run asked Claude for the same 800 labels again and kept none, and most
  services never got a label. (#32)
- Ingest stops starting Claude requests and website lookups before Lambda's 15-minute
  limit, so it always saves its caches and writes the snapshot. A run that reached the
  limit lost all of its work and wrote nothing. The first run of 0.2.0 took 753 of the
  900 seconds. (#32)
- A push to `develop` no longer cancels an image build for a release tag or a manual
  promotion run; each event and ref builds on its own. (#29)

## [0.2.0] - 2026-10-29

### Added

- **Several federations at once.** `federation` on `/v1/services` takes a comma list
  or repeated parameters, and matches a service registered by any of them. The
  "Registered by" facet is a multi-select, and plain-language searches keep every
  federation they name ("registered by SWAMID or DFN-AAI"). (#9)
- **Production, test, staging and development.** Every service carries an
  `environment`, read from markers in its entityID, names and endpoints, or else from
  Claude's summary, with where the reading came from. `environment` is a filter and a
  facet, and "test instances of Canvas" reads as one. (#14)
- **Regions.** `region` on `/v1/services` takes UN M49 regions and dated political
  groupings, and `country` takes several countries; together they are one set of
  places. `/v1/regions` lists every region with its countries and service count, and
  results say what each region meant. A federation is in a region when any of its
  countries is. (#15)
- **Multilateral and bilateral services.** Each service is labelled `multilateral`,
  `bilateral` or `unknown`: tenant clusters outside eduGAIN are bilateral, Claude
  labels the rest in ingest, and R&S or REFEDS access categories in eduGAIN suggest
  multilateral where Claude has not answered. `sharing` is a filter and a facet, and
  service pages say who a service is open to. "Multilateral" never promises access:
  that still depends on attribute release and any subscription. (#16)
- **More groupings, kept as dated data.** Schengen, the euro area, the Nordic Council,
  NATO, Five Eyes, the OECD, the G7 and G20, ASEAN, APEC, Mercosur, USMCA, the African
  Union, the GCC, the Commonwealth and the research-network regions (GÉANT, RedCLARA,
  APAN, WACREN, UbuntuNet, ASREN) join the UN M49 regions, the EU, the EEA and BRICS in
  `crates/catalog-core/data/regions.json`, each with its source and the date it was
  checked. A test fails once a list is a year old. (#20)
- **Africa's regional blocs.** ECOWAS, SADC, EAC, COMESA, ECCAS, IGAD, CEN-SAD, the Arab
  Maghreb Union, WAEMU, CEMAC, the CFA franc zone, SACU, AfCFTA state parties and the
  Arab League. A region's chip lists members that left, with the date they left. (#22)
- **Who runs a service.** Each service carries the `sectors` of the organization that
  registered it (academia, research, commercial, libraries, museums, government,
  healthcare, K–12, publishers, nonprofit, NRENs), from the curation overlay, rules
  over the organization's name and domain, or else one Claude reading per
  organization, with `sector_source` saying which. `sector` is a filter and a facet,
  and "government agencies" or "commercial vendors in Europe" read as one. (#23)
- **Example searches.** `/v1/examples` serves one tested example for each search
  behavior; the landing page rotates through them and About lists them all with a
  "How to search" guide. A test reads every example and fails if one stops finding
  what it shows. (#21)
- **Release notes.** `/v1/meta` reports the running `version`, `/v1/releases` and
  `/v1/releases/{version}` serve this changelog, and the footer links the version to
  its notes.

### Changed

- The metadata parser moved to quick-xml 0.42, which rejects an aggregate that is not
  valid UTF-8 as a whole rather than patching it field by field. Parsing every entity
  in the InCommon and eduGAIN aggregates gives the same result as before. (#1, #11)
- Logos: a failed website lookup is retried within a run, transient failures (DNS,
  timeouts, TLS) are retried after six hours instead of three days, a run stops
  looking up after twelve unreachable sites in a row, and the per-run cap rose from
  150 to 300. Ingest reports why each logo is missing. (#18)
- "Library services" and "library SPs" now mean services run by libraries
  (`sector=libraries`), and "museum services" and "museum SPs" services run by museums.
  "Library" or "museum" alone still searches the word, so "library management system"
  is a subject. "R&S library services in Sweden" changes meaning with this. (#26)
- Dependencies: lambda_http 1.3, lambda_runtime 1.5, tower-http 0.7, utoipa 6, sha1
  0.11 and sha2 0.11. (#2, #3, #5–#8)

### Fixed

- Every grouping in `regions.json` is now checked against a page read from its
  source, and its `url` points at that page. Dates the source gives only to the month
  or year are no longer given to the day. Corrections include the UK leaving the EU on
  2020-01-31 (recorded in `left`), Morocco rejoining the African Union on 2017-01-31,
  and the G7's current membership dating from Russia's suspension in March 2014. (#25)
- The image's smoke test can read its snapshot on Linux runners. (#12)

### Security

- CI runs formatting, clippy, the tests and a ratchet-only coverage gate, checks
  Terraform, and holds dependencies to a permissive license allow-list. A weekly
  RustSec scan and Dependabot watch the dependencies. Ten advisories found by the
  first scan are resolved. (#1)
- The image ships the license, the attribution notice and the dependencies' license
  texts, generated from the `Cargo.lock` it is built from. (#10)

## [0.1.0] - 2026-10-29

### Added

- A searchable catalog of the SAML service providers in the InCommon and eduGAIN
  metadata aggregates: ingest (with signature checks), a JSON API with an OpenAPI
  document, plain-language search, providers, federations, categories and requested
  attributes, and a static web front end. It runs locally with `make dev` and in AWS
  as two Lambda functions from one container image.

[Unreleased]: https://github.com/incommon/InCatalog/compare/v0.5.3...develop
[0.5.3]: https://github.com/incommon/InCatalog/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/incommon/InCatalog/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/incommon/InCatalog/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/incommon/InCatalog/compare/v0.4.5...v0.5.0
[0.4.5]: https://github.com/incommon/InCatalog/compare/v0.4.4...v0.4.5
[0.4.4]: https://github.com/incommon/InCatalog/compare/v0.4.3...v0.4.4
[0.4.3]: https://github.com/incommon/InCatalog/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/incommon/InCatalog/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/incommon/InCatalog/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/incommon/InCatalog/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/incommon/InCatalog/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/incommon/InCatalog/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/incommon/InCatalog/tree/v0.1.0
