# ✅ App Build Check Sheet — follow pannu, order maathadha

Copy this sheet per project. Tick box tick pannama next phase pogadha.
Oru gate fail-na, angaye nillu, fix pannu, apram dhaan move.

## Phase 0 — Problem
- [ ] One-line problem: yaaruku, enna pain
- [ ] One-line product promise
- [ ] Cut list: enna build panna maatom
- [ ] Success number: eppadi theriyum work aachu-nu

## Phase 1 — References
- [ ] 5–8 reference apps/reels studied
- [ ] Lessons list (copy illa, original only)
- [ ] Anti-reference: enna look venaam (slop genre name pannu)

## Phase 2 — Mock first 🎨
- [ ] ONE perfect mock image create panniyachu
- [ ] User verdict: approved / changes (date + wording record)
- [ ] **No verdict = no code**
- [ ] Mock file saved: `docs/mocks/<name>-approved.<ext>`

## Phase 3 — Design system lock
- [ ] Colours sampled from mock (hex list, one accent)
- [ ] Semantic colours locked (approve green / reject red)
- [ ] Fonts: family + licence + sizes + weights + letter-spacing
- [ ] Spacing grid: 8px system (4/8/16/24/32)
- [ ] Radius, border, shadow tokens
- [ ] Tokens ONE file-la: `src/tokens.css` illa `docs/DESIGN.md`

## Phase 4 — Icon library 🗂️
- [ ] `assets/icon-library/brand/` — exact locked logo file
- [ ] `assets/icon-library/ui/` — ella UI icons, one set, one weight
- [ ] `assets/icon-library/agents/` — ella agent/brand logos
- [ ] `assets/icon-library/manifest.json` — id, file, aliases, licence
- [ ] `assets/icon-library/README.md` — rules + licences
- [ ] `contact-sheet.html` — ella icon-um rendered check
- [ ] Unknown agent = generic icon. **Initials/emoji/redraw = bug**
- [ ] Duplicate icon folders illa (one library dhaan)

## Phase 5 — Exact assets
- [ ] Logo exact file, hash identical: rail / favicon / README / app icon
- [ ] App icon sizes: 1024 / 512 / 192 / 64 / 32 / 16
- [ ] Fonts bundled inline (offline) illa system font decision record
- [ ] Third-party notices: `docs/THIRD_PARTY_NOTICES.md`

## Phase 6 — File structure 📁 (build munnadiye list pannu)

```
project/
├── README.md              # logo, hook, install, screenshots, licence
├── CHANGELOG.md           # ovvoru release-um entry
├── LICENSE
├── AGENTS.md              # master brief, rules
├── DECISIONS.md           # product decisions record
├── Cargo.toml / package.json
├── Cargo.lock             # commit pannu
├── .gitignore             # target/, *.db, secrets, local files
├── .github/workflows/     # CI + release (3 OS)
├── src/
│   ├── main.rs            # entry, CLI
│   ├── app.rs             # app server / shell
│   ├── app_page.html      # UI (tokens mattum, ad-hoc values illa)
│   ├── db.rs              # data layer
│   ├── <feature>.rs       # oru feature = oru file
│   └── ...
├── assets/
│   ├── <app>-logo.svg     # exact locked logo
│   ├── <app>-logo-512.png
│   └── icon-library/
│       ├── brand/  ui/  agents/
│       ├── manifest.json
│       ├── README.md
│       └── contact-sheet.html
├── docs/
│   ├── DESIGN.md          # design system + tokens
│   ├── ICON-LIBRARY.md
│   ├── THIRD_PARTY_NOTICES.md
│   ├── mocks/             # approved mock mattum, pazhaya delete/archive
│   └── screenshots/       # real captures, labelled
├── tests/
│   └── integration.rs     # CLI + security tests
├── examples/              # demo seed / sample data (thevai-na)
└── packaging/             # install.sh / install.ps1 / installers
```

- [ ] Tree mela irukura maadhiri irukka-nu audit panniyachu
- [ ] Duplicate folders/files illa
- [ ] Pazhaya mocks/docs delete illa archive, confuse pannaadhu
- [ ] Secrets repo-la illa (.gitignore check)

## Phase 7 — Code, one screen first
- [ ] First screen mock pixel-match
- [ ] Side-by-side compare: mock vs app, drift % honest-a name pannu
- [ ] Drift >10% na next screen pogadha, fix pannu
- [ ] Rest screens adhe tokens/icons, ovvonnulayum drift check

## Phase 8 — Real data + states
- [ ] Real/demo data, mock data illa
- [ ] Empty state, loading, error, success ellaam
- [ ] First-run experience: empty app dead-a theriya koodaadhu

## Phase 9 — Bug hunt 🔍 (present panna munnadi)
- [ ] Recording frame-by-frame paathachu
- [ ] Overlap / clipping / word-wrap / alignment
- [ ] Letter-spacing, grid position, spacing audit
- [ ] Contrast WCAG check
- [ ] Touch targets ≥28px, keyboard traps (Ctrl+A approve panna koodaadhu)
- [ ] Mobile overflow check
- [ ] Logo/icon drift check ella surface-layum

## Phase 10 — Proof
- [ ] Tests pass (count sollu)
- [ ] Install + run verify panniyachu, assume pannala
- [ ] Screenshot real capture; preview render-na label image-layum message-layum
- [ ] "Premium" claim illa — show pannu, user judge pannuvaan

## Phase 11 — Verdict → publish
- [ ] Look verdict user kitta irundhu vandhachu
- [ ] Apram dhaan push / publish / post
- [ ] README + CHANGELOG update
- [ ] Release tag + installers (3 OS) verify

---
**Order dhaan product:** problem → references → mock → verdict →
design system → icon library → exact assets → file structure →
code → bug hunt → proof → verdict → publish.

## Premium app checklist

**Premium na features adhigam illa, oru velaiya flawless-ah pannradhu.**

### Product
- [ ] Oru core problem, oru hero flow
- [ ] User first 60 seconds-la value paakanum
- [ ] Scope lock code-ku munnadi: MVP-la enna *illa* nu ezhudhu

### Design
- [ ] Design tokens (color, type, spacing 4/8 grid), reusable components
- [ ] Ovvoru screen: loading, empty, error, offline, success states
- [ ] 150–300ms purposeful animation, haptics, dark mode
- [ ] Accessibility: contrast, font scaling, screen reader, 44–48px touch targets

### Engineering
- [ ] Feature-wise clean architecture, strict typing (TypeScript/Rust)
- [ ] Optimistic UI, caching, offline support
- [ ] Cold start <2 seconds, smooth 60fps
- [ ] Git branches, PR review, CI/CD, staging + production separate

### Security
- [ ] Secrets app-la vekka koodadhu
- [ ] Server-side auth checks, row-level access, rate limiting
- [ ] Health/sensitive data: encryption, consent, DPDP Act compliance

### Quality + launch
- [ ] Core flows automated tests
- [ ] Low-end Android real device testing
- [ ] Crash reporting (Sentry/Crashlytics), analytics, feature flags
- [ ] Staged rollout
- [ ] Launch apram retention D1/D7/D30 paathu iterate

### Real premium test
- [ ] Slow network-la odanju pogama irukku
- [ ] Thappana input handle pannudhu
- [ ] App-a paadhila close panna state safe
