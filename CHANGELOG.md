# Changelog

## [0.12.0] (2026-12-31)

### Features

- **skills:** remove the upskill- prefix from the seven skill names ([#778])
  ([9b729bb])
- remove the COMMAND.md item kind ([#774]) ([1541033])

### Bug Fixes

- **ci:** fail the summary job unless every job succeeded ([#777]) ([8fd0276])
- **add:** write the alias of --as as the generated name ([#775]) ([86d26af])

### Documentation

- **adr:** commands are skills, and the plugin gives the name prefix (AD-0051)
  ([#772]) ([d7cb257])

### BREAKING CHANGES

- the skills of the bundle upskill have new names without the prefix upskill-.
  `upskill update` removes the old names. It installs the new names only for an
  install of the bundle upskill.
- `COMMAND.md` is no longer an item, `upskill new command` is an error, and
  `items.commands` in a bundle is ignored as any other unknown key. Rename
  `COMMAND.md` to `SKILL.md` and list it under `items.skills`. Add
  `disable-model-invocation: true` if only the user should start it.

[0.12.0]: https://github.com/driftsys/upskill/compare/v0.11.0...v0.12.0
[9b729bb]: https://github.com/driftsys/upskill/commit/9b729bb
[#778]: https://github.com/driftsys/upskill/issues/778
[1541033]: https://github.com/driftsys/upskill/commit/1541033
[#774]: https://github.com/driftsys/upskill/issues/774
[8fd0276]: https://github.com/driftsys/upskill/commit/8fd0276
[#777]: https://github.com/driftsys/upskill/issues/777
[86d26af]: https://github.com/driftsys/upskill/commit/86d26af
[#775]: https://github.com/driftsys/upskill/issues/775
[d7cb257]: https://github.com/driftsys/upskill/commit/d7cb257
[#772]: https://github.com/driftsys/upskill/issues/772

## [0.11.0] (2026-12-24)

### Documentation

- **adr:** accept rules of a plugin through hooks (AD-0050) ([#764]) ([409b371])
- **technotes:** add the ecosystem studies and the steering decisions ([#763])
  ([5c33eb9])
- **adr:** Codex project rules through a committed index and one reader hook
  (AD-0049) ([#762]) ([f45fac6])

### Bug Fixes

- **pack:** print a rule when the client home variable is set ([#770])
  ([5fc8a40])

### Features

- **pack:** deliver the always-on rules of a bundle through plugin hooks
  ([#768]) ([dc4d8b6]), refs [#765], [#765]

### BREAKING CHANGES

- `upskill pack` has no `--source` option and no longer writes the `init` skill.

[0.11.0]: https://github.com/driftsys/upskill/compare/v0.10.2...v0.11.0
[409b371]: https://github.com/driftsys/upskill/commit/409b371
[#764]: https://github.com/driftsys/upskill/issues/764
[5c33eb9]: https://github.com/driftsys/upskill/commit/5c33eb9
[#763]: https://github.com/driftsys/upskill/issues/763
[f45fac6]: https://github.com/driftsys/upskill/commit/f45fac6
[#762]: https://github.com/driftsys/upskill/issues/762
[5fc8a40]: https://github.com/driftsys/upskill/commit/5fc8a40
[#770]: https://github.com/driftsys/upskill/issues/770
[dc4d8b6]: https://github.com/driftsys/upskill/commit/dc4d8b6
[#768]: https://github.com/driftsys/upskill/issues/768
[#765]: https://github.com/driftsys/upskill/issues/765

## [0.10.2] (2026-12-11)

### Bug Fixes

- quote a leading tilde, read old configs in search, and note an unreadable
  lockfile ([#708], [#730], [#740], [#741], [#742]) ([#756]) ([83c067d])

### Features

- **release:** ship native Windows binaries with a PowerShell installer ([#757])
  ([33a93dc])

[0.10.2]: https://github.com/driftsys/upskill/compare/v0.10.1...v0.10.2
[83c067d]: https://github.com/driftsys/upskill/commit/83c067d
[#708]: https://github.com/driftsys/upskill/issues/708
[#730]: https://github.com/driftsys/upskill/issues/730
[#740]: https://github.com/driftsys/upskill/issues/740
[#741]: https://github.com/driftsys/upskill/issues/741
[#742]: https://github.com/driftsys/upskill/issues/742
[#756]: https://github.com/driftsys/upskill/issues/756
[33a93dc]: https://github.com/driftsys/upskill/commit/33a93dc
[#757]: https://github.com/driftsys/upskill/issues/757

## [0.10.1] (2026-12-09)

### Bug Fixes

- **update:** keep a dropped bundle member that an unevaluated item requires
  ([#750]) ([#753]) ([2076267])

[0.10.1]: https://github.com/driftsys/upskill/compare/v0.10.0...v0.10.1
[2076267]: https://github.com/driftsys/upskill/commit/2076267
[#750]: https://github.com/driftsys/upskill/issues/750
[#753]: https://github.com/driftsys/upskill/issues/753

## [0.10.0] (2026-12-08)

### Bug Fixes

- **update:** make bundle membership independent of source order ([#712])
  ([#749]) ([68bc5a9]), closes [#712]
- **add:** make the exclude removal survive a killed process ([#714]) ([#748])
  ([aeba49b]), closes [#714]
- **update:** keep permissions and recover the write path after an interrupt or
  on Windows ([#722]) ([#747]) ([1223697])
- **add, update:** limit bundle plugin installs to the selected clients ([#743])
  ([#744]) ([0c3ca95])
- bootstrap token on stdin with one retry, notice lock clock skew, and test and
  doc upkeep ([#594], [#600], [#630], [#697]) ([#736]) ([d64a87f])
- **update:** ask for a plugin, MCP server or bundle record that a bundle adds
  ([#566]) ([#732]) ([32d9ca1])
- **update:** remove the temporary clone on Ctrl-C at the question, and print
  skipped sources first ([#505], [#512], [#556]) ([#729]) ([4c93f18])
- **add:** accept Windows relative sources, refuse an outer source over another
  source, and keep global opencode modules ([#482], [#561], [#545]) ([#725])
  ([7e289e2])
- **update:** compare text files with line endings normalised, and adopt only
  planned files ([#491], [#496], [#501]) ([#723]) ([6f21ccf])
- **update:** keep permission bits, replace an empty directory at a recorded
  path, and count written files ([#483], [#486], [#493]) ([#720]) ([04120dc])
- **plugin:** install a Copilot plugin when its marketplace is already
  registered from the same source ([#718]) ([#719]) ([ff2c1b7])
- **doctor:** report pending-only paths, leftover temporary files and unrecorded
  earlier global files ([#498], [#519], [#520]) ([#716]) ([6a64885])
- **add:** remove an excluded item before the lockfile save ([#614], [#618])
  ([#713]) ([e2ae113])
- **update:** resolve requires of a hidden item, and keep direct items and
  orphans across sources ([#693], [#694], [#628]) ([#711]) ([5441340])
- **doctor:** report an MCP record of a removed bundle once, and remove it per
  bundle ([#674], [#675]) ([#707]) ([92da683])

### Features

- **config:** project manifest upskill.toml with recommended global bundles and
  plugins ([#734]) ([557f42a]), refs [#731], [#727]

### Documentation

- correct format, lint, doctor, ADR status and add statements ([#476], [#485],
  [#625]) ([#739]) ([ba1e52d])

### BREAKING CHANGES

- upgrade the whole team before committing a migrated upskill.toml, because an
  older upskill reads only .upskill/config.yaml and, without it, generates for
  every client.

[0.10.0]: https://github.com/driftsys/upskill/compare/v0.9.9...v0.10.0
[68bc5a9]: https://github.com/driftsys/upskill/commit/68bc5a9
[#712]: https://github.com/driftsys/upskill/issues/712
[#749]: https://github.com/driftsys/upskill/issues/749
[aeba49b]: https://github.com/driftsys/upskill/commit/aeba49b
[#714]: https://github.com/driftsys/upskill/issues/714
[#748]: https://github.com/driftsys/upskill/issues/748
[1223697]: https://github.com/driftsys/upskill/commit/1223697
[#722]: https://github.com/driftsys/upskill/issues/722
[#747]: https://github.com/driftsys/upskill/issues/747
[0c3ca95]: https://github.com/driftsys/upskill/commit/0c3ca95
[#743]: https://github.com/driftsys/upskill/issues/743
[#744]: https://github.com/driftsys/upskill/issues/744
[d64a87f]: https://github.com/driftsys/upskill/commit/d64a87f
[#594]: https://github.com/driftsys/upskill/issues/594
[#600]: https://github.com/driftsys/upskill/issues/600
[#630]: https://github.com/driftsys/upskill/issues/630
[#697]: https://github.com/driftsys/upskill/issues/697
[#736]: https://github.com/driftsys/upskill/issues/736
[32d9ca1]: https://github.com/driftsys/upskill/commit/32d9ca1
[#566]: https://github.com/driftsys/upskill/issues/566
[#732]: https://github.com/driftsys/upskill/issues/732
[4c93f18]: https://github.com/driftsys/upskill/commit/4c93f18
[#505]: https://github.com/driftsys/upskill/issues/505
[#512]: https://github.com/driftsys/upskill/issues/512
[#556]: https://github.com/driftsys/upskill/issues/556
[#729]: https://github.com/driftsys/upskill/issues/729
[7e289e2]: https://github.com/driftsys/upskill/commit/7e289e2
[#482]: https://github.com/driftsys/upskill/issues/482
[#561]: https://github.com/driftsys/upskill/issues/561
[#545]: https://github.com/driftsys/upskill/issues/545
[#725]: https://github.com/driftsys/upskill/issues/725
[6f21ccf]: https://github.com/driftsys/upskill/commit/6f21ccf
[#491]: https://github.com/driftsys/upskill/issues/491
[#496]: https://github.com/driftsys/upskill/issues/496
[#501]: https://github.com/driftsys/upskill/issues/501
[#723]: https://github.com/driftsys/upskill/issues/723
[04120dc]: https://github.com/driftsys/upskill/commit/04120dc
[#483]: https://github.com/driftsys/upskill/issues/483
[#486]: https://github.com/driftsys/upskill/issues/486
[#493]: https://github.com/driftsys/upskill/issues/493
[#720]: https://github.com/driftsys/upskill/issues/720
[ff2c1b7]: https://github.com/driftsys/upskill/commit/ff2c1b7
[#718]: https://github.com/driftsys/upskill/issues/718
[#719]: https://github.com/driftsys/upskill/issues/719
[6a64885]: https://github.com/driftsys/upskill/commit/6a64885
[#498]: https://github.com/driftsys/upskill/issues/498
[#519]: https://github.com/driftsys/upskill/issues/519
[#520]: https://github.com/driftsys/upskill/issues/520
[#716]: https://github.com/driftsys/upskill/issues/716
[e2ae113]: https://github.com/driftsys/upskill/commit/e2ae113
[#614]: https://github.com/driftsys/upskill/issues/614
[#618]: https://github.com/driftsys/upskill/issues/618
[#713]: https://github.com/driftsys/upskill/issues/713
[5441340]: https://github.com/driftsys/upskill/commit/5441340
[#693]: https://github.com/driftsys/upskill/issues/693
[#694]: https://github.com/driftsys/upskill/issues/694
[#628]: https://github.com/driftsys/upskill/issues/628
[#711]: https://github.com/driftsys/upskill/issues/711
[92da683]: https://github.com/driftsys/upskill/commit/92da683
[#674]: https://github.com/driftsys/upskill/issues/674
[#675]: https://github.com/driftsys/upskill/issues/675
[#707]: https://github.com/driftsys/upskill/issues/707
[557f42a]: https://github.com/driftsys/upskill/commit/557f42a
[#734]: https://github.com/driftsys/upskill/issues/734
[#731]: https://github.com/driftsys/upskill/issues/731
[#727]: https://github.com/driftsys/upskill/issues/727
[ba1e52d]: https://github.com/driftsys/upskill/commit/ba1e52d
[#476]: https://github.com/driftsys/upskill/issues/476
[#485]: https://github.com/driftsys/upskill/issues/485
[#625]: https://github.com/driftsys/upskill/issues/625
[#739]: https://github.com/driftsys/upskill/issues/739

## [0.9.9] (2026-11-30)

### Documentation

- **update:** fix the doc drift and test gaps left by PR [#665] ([#683])
  ([#692]) ([aab1f4b])
- **roadmap:** mark stage 2 as released and update the stage 1 status ([#689])
  ([1cc03c5])

### Refactoring

- one list of entry files and one file-name-to-kind function ([#644]) ([#695])
  ([340f7c5])

### Bug Fixes

- **update:** install a renamed item of the same source folder ([#699]) ([#703])
  ([16ca187])
- **install:** write no hand-shake files in the global scope, and handle skipped
  rules and case-only renames ([#518], [#494]) ([#700]) ([d44ec6d])
- **bundle:** refuse a bundle item name that resolves to no item ([#642])
  ([#698]) ([0e93416]), closes [#642]
- **lint:** check the items that pack finds, one category level down and in
  hidden directories ([#663], [#691]) ([#696]) ([25dc9b8]), closes [#691],
  [#663]
- **lint:** skip an unreadable subdirectory when searching for bundles ([#617])
  ([#690]) ([2a0fa49])

[0.9.9]: https://github.com/driftsys/upskill/compare/v0.9.8...v0.9.9
[aab1f4b]: https://github.com/driftsys/upskill/commit/aab1f4b
[#665]: https://github.com/driftsys/upskill/issues/665
[#683]: https://github.com/driftsys/upskill/issues/683
[#692]: https://github.com/driftsys/upskill/issues/692
[1cc03c5]: https://github.com/driftsys/upskill/commit/1cc03c5
[#689]: https://github.com/driftsys/upskill/issues/689
[340f7c5]: https://github.com/driftsys/upskill/commit/340f7c5
[#644]: https://github.com/driftsys/upskill/issues/644
[#695]: https://github.com/driftsys/upskill/issues/695
[16ca187]: https://github.com/driftsys/upskill/commit/16ca187
[#699]: https://github.com/driftsys/upskill/issues/699
[#703]: https://github.com/driftsys/upskill/issues/703
[d44ec6d]: https://github.com/driftsys/upskill/commit/d44ec6d
[#518]: https://github.com/driftsys/upskill/issues/518
[#494]: https://github.com/driftsys/upskill/issues/494
[#700]: https://github.com/driftsys/upskill/issues/700
[0e93416]: https://github.com/driftsys/upskill/commit/0e93416
[#642]: https://github.com/driftsys/upskill/issues/642
[#698]: https://github.com/driftsys/upskill/issues/698
[25dc9b8]: https://github.com/driftsys/upskill/commit/25dc9b8
[#663]: https://github.com/driftsys/upskill/issues/663
[#691]: https://github.com/driftsys/upskill/issues/691
[#696]: https://github.com/driftsys/upskill/issues/696
[2a0fa49]: https://github.com/driftsys/upskill/commit/2a0fa49
[#617]: https://github.com/driftsys/upskill/issues/617
[#690]: https://github.com/driftsys/upskill/issues/690

## [0.9.8] (2026-11-29)

### Bug Fixes

- **pack:** resolve Copilot CLI hook paths from COPILOT_PLUGIN_ROOT ([#671])
  ([#677]) ([3f3cd18]), refs [#671], [#671]
- **doctor:** report MCP records of a bundle that is no longer installed
  ([#676]) ([1efb238])

### Documentation

- release plugin output after the T5 smoke test ([#637]) ([#687]) ([365869d]),
  closes [#637]
- **technotes:** record the T5 results of plugin output ([#637]) ([#686])
  ([99d88eb]), refs [#637]
- **technotes:** make the T5 checklist ready for a trustworthy run ([#637])
  ([#685]) ([9ae3521]), refs [#637]

[0.9.8]: https://github.com/driftsys/upskill/compare/v0.9.7...v0.9.8
[3f3cd18]: https://github.com/driftsys/upskill/commit/3f3cd18
[#671]: https://github.com/driftsys/upskill/issues/671
[#677]: https://github.com/driftsys/upskill/issues/677
[1efb238]: https://github.com/driftsys/upskill/commit/1efb238
[#676]: https://github.com/driftsys/upskill/issues/676
[365869d]: https://github.com/driftsys/upskill/commit/365869d
[#637]: https://github.com/driftsys/upskill/issues/637
[#687]: https://github.com/driftsys/upskill/issues/687
[99d88eb]: https://github.com/driftsys/upskill/commit/99d88eb
[#686]: https://github.com/driftsys/upskill/issues/686
[9ae3521]: https://github.com/driftsys/upskill/commit/9ae3521
[#685]: https://github.com/driftsys/upskill/issues/685

## [0.9.7] (2026-11-27)

### Documentation

- describe the packed bundle plugins of driftsys/metapowers ([#636]) ([#682])
  ([175a6c7]), closes [#636]

### Bug Fixes

- **update:** remove a bundle or item that left its source ([#649]) ([#665])
  ([b382883]), closes [#649]
- **pack:** remove a skipped output entry and fail an --all run that packs
  nothing ([#678]) ([#681]) ([8cb3112]), closes [#678]

[0.9.7]: https://github.com/driftsys/upskill/compare/v0.9.6...v0.9.7
[175a6c7]: https://github.com/driftsys/upskill/commit/175a6c7
[#636]: https://github.com/driftsys/upskill/issues/636
[#682]: https://github.com/driftsys/upskill/issues/682
[b382883]: https://github.com/driftsys/upskill/commit/b382883
[#649]: https://github.com/driftsys/upskill/issues/649
[#665]: https://github.com/driftsys/upskill/issues/665
[8cb3112]: https://github.com/driftsys/upskill/commit/8cb3112
[#678]: https://github.com/driftsys/upskill/issues/678
[#681]: https://github.com/driftsys/upskill/issues/681

## [0.9.6] (2026-11-26)

### Documentation

- **skills:** match the count to the list in upskill-evaluating-prompts ([#664])
  ([8ec0b99]), closes [#652]

### Reverts

- **update:** undo the vanished-bundle handling of [#668] ([#679]) ([d12c389])

### Features

- **pack:** refuse or skip a bundle with nothing to pack ([#658]) ([#660])
  ([778ec07]), closes [#658]

### Bug Fixes

- **update:** drop the plugin records of a bundle that is no longer required
  ([#670]) ([#673]) ([80814de])
- **update:** handle bundles and items that left the source ([#668])
  ([4abc94c]), refs [#649], [#649]
- **notice:** run the release check when a lockfile cannot be parsed ([#667])
  ([ab03dbe]), closes [#650]
- **notice:** keep the reported release of either run when caches merge ([#662])
  ([232a98e]), closes [#651]
- set the plugin version to the release version at each bump ([#661])
  ([02c3d81]), closes [#659]

[0.9.6]: https://github.com/driftsys/upskill/compare/v0.9.5...v0.9.6
[8ec0b99]: https://github.com/driftsys/upskill/commit/8ec0b99
[#664]: https://github.com/driftsys/upskill/issues/664
[#652]: https://github.com/driftsys/upskill/issues/652
[d12c389]: https://github.com/driftsys/upskill/commit/d12c389
[#668]: https://github.com/driftsys/upskill/issues/668
[#679]: https://github.com/driftsys/upskill/issues/679
[778ec07]: https://github.com/driftsys/upskill/commit/778ec07
[#658]: https://github.com/driftsys/upskill/issues/658
[#660]: https://github.com/driftsys/upskill/issues/660
[80814de]: https://github.com/driftsys/upskill/commit/80814de
[#670]: https://github.com/driftsys/upskill/issues/670
[#673]: https://github.com/driftsys/upskill/issues/673
[4abc94c]: https://github.com/driftsys/upskill/commit/4abc94c
[#649]: https://github.com/driftsys/upskill/issues/649
[ab03dbe]: https://github.com/driftsys/upskill/commit/ab03dbe
[#667]: https://github.com/driftsys/upskill/issues/667
[#650]: https://github.com/driftsys/upskill/issues/650
[232a98e]: https://github.com/driftsys/upskill/commit/232a98e
[#662]: https://github.com/driftsys/upskill/issues/662
[#651]: https://github.com/driftsys/upskill/issues/651
[02c3d81]: https://github.com/driftsys/upskill/commit/02c3d81
[#661]: https://github.com/driftsys/upskill/issues/661
[#659]: https://github.com/driftsys/upskill/issues/659

## [0.9.5] (2026-11-26)

### Bug Fixes

- **update:** keep the recorded clients and kinds of dependency items ([#655])
  ([#656]) ([ce2fb48]), closes [#655]
- **update:** remove the items of a bundle that is no longer required ([#648])
  ([#654]) ([e618fd3])

### Features

- make the upskill plugin the setup path ([#653]) ([a0e9bfc])

[0.9.5]: https://github.com/driftsys/upskill/compare/v0.9.4...v0.9.5
[ce2fb48]: https://github.com/driftsys/upskill/commit/ce2fb48
[#655]: https://github.com/driftsys/upskill/issues/655
[#656]: https://github.com/driftsys/upskill/issues/656
[e618fd3]: https://github.com/driftsys/upskill/commit/e618fd3
[#648]: https://github.com/driftsys/upskill/issues/648
[#654]: https://github.com/driftsys/upskill/issues/654
[a0e9bfc]: https://github.com/driftsys/upskill/commit/a0e9bfc
[#653]: https://github.com/driftsys/upskill/issues/653

## [0.9.4] (2026-11-25)

### Bug Fixes

- **add:** keep required_by links when an exclude removes an item ([#613])
  ([#627]) ([69b0ce2])

### Features

- **pack:** build several bundles and write the marketplace files with --catalog
  ([#635]) ([#646]) ([5252b86])
- add the hook item kind and write context and command hooks in pack ([#631])
  ([#645]) ([310feb9])
- add the command item kind and render commands and init as skills in pack
  ([#632]) ([#643]) ([2a522a0])
- **pack:** add the bundle key lsps and write LSP servers into the plugin
  ([#634]) ([#641]) ([7bcc5dd])
- **pack:** write the MCP servers of a bundle into its plugin ([#633]) ([#639])
  ([924e0fe])

### Documentation

- **adr:** accept ADR-0046 for the plugin MVP ([#623]) ([#638]) ([5295372])
- finalize the roadmap and triage the working documents ([#536]) ([#620])
  ([b5d4590]), refs [#536], [#536], [#536], [#536]

[0.9.4]: https://github.com/driftsys/upskill/compare/v0.9.3...v0.9.4
[69b0ce2]: https://github.com/driftsys/upskill/commit/69b0ce2
[#613]: https://github.com/driftsys/upskill/issues/613
[#627]: https://github.com/driftsys/upskill/issues/627
[5252b86]: https://github.com/driftsys/upskill/commit/5252b86
[#635]: https://github.com/driftsys/upskill/issues/635
[#646]: https://github.com/driftsys/upskill/issues/646
[310feb9]: https://github.com/driftsys/upskill/commit/310feb9
[#631]: https://github.com/driftsys/upskill/issues/631
[#645]: https://github.com/driftsys/upskill/issues/645
[2a522a0]: https://github.com/driftsys/upskill/commit/2a522a0
[#632]: https://github.com/driftsys/upskill/issues/632
[#643]: https://github.com/driftsys/upskill/issues/643
[7bcc5dd]: https://github.com/driftsys/upskill/commit/7bcc5dd
[#634]: https://github.com/driftsys/upskill/issues/634
[#641]: https://github.com/driftsys/upskill/issues/641
[924e0fe]: https://github.com/driftsys/upskill/commit/924e0fe
[#633]: https://github.com/driftsys/upskill/issues/633
[#639]: https://github.com/driftsys/upskill/issues/639
[5295372]: https://github.com/driftsys/upskill/commit/5295372
[#623]: https://github.com/driftsys/upskill/issues/623
[#638]: https://github.com/driftsys/upskill/issues/638
[b5d4590]: https://github.com/driftsys/upskill/commit/b5d4590
[#536]: https://github.com/driftsys/upskill/issues/536
[#620]: https://github.com/driftsys/upskill/issues/620

## [0.9.3] (2026-11-23)

### Documentation

- correct older opencode and doctor statements ([#595]) ([#597]) ([e987f01])

### Bug Fixes

- **lockfile:** write schema 3 so older upskill refuses a lockfile with excludes
  ([#621]) ([917074f])
- **update:** apply the excludes of earlier add commands ([#570]) ([#608])
  ([f7cc92b])
- **bundle:** skip an unreadable subdirectory in the bundle search ([#611])
  ([#616]) ([4c07051]), closes [#611]
- **discovery:** return read errors of kind directories in the registry search
  ([#610]) ([#612]) ([2d94428]), closes [#610]
- **discovery:** return the read error of an unreadable category directory
  ([#607]) ([#609]) ([17a6b16]), closes [#607]
- **doctor:** report an unreadable source with its read error ([#605]) ([#606])
  ([0b45fc1]), closes [#605]
- **doctor:** resolve a .bundle.yaml source to its registry root ([#602])
  ([#604]) ([9849cb3])
- **notice:** treat a lock created after the clock reading as busy ([#599])
  ([#601]) ([2cedde1]), closes [#599]
- **opencode:** report orphan global rule entries in doctor ([#596]) ([#603])
  ([3a92d9a])
- review debt of PR [#588] pass 2 ([#589]) ([#598]) ([3a117bf]), closes [#589]
- **ci:** authenticate the bootstrap release lookup with GITHUB_TOKEN ([#591])
  ([#592]) ([b7091d8]), closes [#591]
- **opencode:** resolve the review follow-ups of [#584] and [#590] ([#585])
  ([#593]) ([d6c29f8])
- review debt of upskill pack, notice lock and provenance ([#570], [#321],
  [#348]) ([#588]) ([fd7101c])
- **opencode:** register globally installed rules in the global opencode config
  ([#581]) ([#590]) ([1ae7cfb])

[0.9.3]: https://github.com/driftsys/upskill/compare/v0.9.2...v0.9.3
[e987f01]: https://github.com/driftsys/upskill/commit/e987f01
[#595]: https://github.com/driftsys/upskill/issues/595
[#597]: https://github.com/driftsys/upskill/issues/597
[917074f]: https://github.com/driftsys/upskill/commit/917074f
[#621]: https://github.com/driftsys/upskill/issues/621
[f7cc92b]: https://github.com/driftsys/upskill/commit/f7cc92b
[#570]: https://github.com/driftsys/upskill/issues/570
[#608]: https://github.com/driftsys/upskill/issues/608
[4c07051]: https://github.com/driftsys/upskill/commit/4c07051
[#611]: https://github.com/driftsys/upskill/issues/611
[#616]: https://github.com/driftsys/upskill/issues/616
[2d94428]: https://github.com/driftsys/upskill/commit/2d94428
[#610]: https://github.com/driftsys/upskill/issues/610
[#612]: https://github.com/driftsys/upskill/issues/612
[17a6b16]: https://github.com/driftsys/upskill/commit/17a6b16
[#607]: https://github.com/driftsys/upskill/issues/607
[#609]: https://github.com/driftsys/upskill/issues/609
[0b45fc1]: https://github.com/driftsys/upskill/commit/0b45fc1
[#605]: https://github.com/driftsys/upskill/issues/605
[#606]: https://github.com/driftsys/upskill/issues/606
[9849cb3]: https://github.com/driftsys/upskill/commit/9849cb3
[#602]: https://github.com/driftsys/upskill/issues/602
[#604]: https://github.com/driftsys/upskill/issues/604
[2cedde1]: https://github.com/driftsys/upskill/commit/2cedde1
[#599]: https://github.com/driftsys/upskill/issues/599
[#601]: https://github.com/driftsys/upskill/issues/601
[3a92d9a]: https://github.com/driftsys/upskill/commit/3a92d9a
[#596]: https://github.com/driftsys/upskill/issues/596
[#603]: https://github.com/driftsys/upskill/issues/603
[3a117bf]: https://github.com/driftsys/upskill/commit/3a117bf
[#588]: https://github.com/driftsys/upskill/issues/588
[#589]: https://github.com/driftsys/upskill/issues/589
[#598]: https://github.com/driftsys/upskill/issues/598
[b7091d8]: https://github.com/driftsys/upskill/commit/b7091d8
[#591]: https://github.com/driftsys/upskill/issues/591
[#592]: https://github.com/driftsys/upskill/issues/592
[d6c29f8]: https://github.com/driftsys/upskill/commit/d6c29f8
[#584]: https://github.com/driftsys/upskill/issues/584
[#590]: https://github.com/driftsys/upskill/issues/590
[#585]: https://github.com/driftsys/upskill/issues/585
[#593]: https://github.com/driftsys/upskill/issues/593
[fd7101c]: https://github.com/driftsys/upskill/commit/fd7101c
[#321]: https://github.com/driftsys/upskill/issues/321
[#348]: https://github.com/driftsys/upskill/issues/348
[1ae7cfb]: https://github.com/driftsys/upskill/commit/1ae7cfb
[#581]: https://github.com/driftsys/upskill/issues/581

## [0.9.2] (2026-11-21)

### Refactoring

- remove the unused capability model and family directive processing ([#473])
  ([#583]) ([9afb4c6]), closes [#473]

### Documentation

- remove per-client override files from the content format ([#539]) ([#580])
  ([831b8fc]), closes [#539], refs [#539], [#539]

### Bug Fixes

- **opencode:** write the global config to ~/.config/opencode and use the
  plugins key ([#565], [#573]) ([#584]) ([bd32202])
- **docs:** fix the rustdoc errors and deny rustdoc warnings in just lint
  ([#559]) ([#582]) ([72d974d]), closes [#559]
- **add:** refuse a git subfolder that is one item directory ([#577]) ([#579])
  ([f9a7eb3]), closes [#577], refs [#577], [#577]
- **add:** refuse a local source that is itself one item directory ([#472],
  [#488]) ([#578]) ([d6152f9]), closes [#472], [#488]
- **update:** print kept notes on stderr in a quiet terminal run ([#508])
  ([#576]) ([eeb14f4]), closes [#508]

[0.9.2]: https://github.com/driftsys/upskill/compare/v0.9.1...v0.9.2
[9afb4c6]: https://github.com/driftsys/upskill/commit/9afb4c6
[#473]: https://github.com/driftsys/upskill/issues/473
[#583]: https://github.com/driftsys/upskill/issues/583
[831b8fc]: https://github.com/driftsys/upskill/commit/831b8fc
[#539]: https://github.com/driftsys/upskill/issues/539
[#580]: https://github.com/driftsys/upskill/issues/580
[bd32202]: https://github.com/driftsys/upskill/commit/bd32202
[#565]: https://github.com/driftsys/upskill/issues/565
[#573]: https://github.com/driftsys/upskill/issues/573
[#584]: https://github.com/driftsys/upskill/issues/584
[72d974d]: https://github.com/driftsys/upskill/commit/72d974d
[#559]: https://github.com/driftsys/upskill/issues/559
[#582]: https://github.com/driftsys/upskill/issues/582
[f9a7eb3]: https://github.com/driftsys/upskill/commit/f9a7eb3
[#577]: https://github.com/driftsys/upskill/issues/577
[#579]: https://github.com/driftsys/upskill/issues/579
[d6152f9]: https://github.com/driftsys/upskill/commit/d6152f9
[#472]: https://github.com/driftsys/upskill/issues/472
[#488]: https://github.com/driftsys/upskill/issues/488
[#578]: https://github.com/driftsys/upskill/issues/578
[eeb14f4]: https://github.com/driftsys/upskill/commit/eeb14f4
[#508]: https://github.com/driftsys/upskill/issues/508
[#576]: https://github.com/driftsys/upskill/issues/576

## [0.9.1] (2026-11-19)

### Documentation

- record the pack marketplace smoke test and the merge of [#569] ([#571])
  ([058ac6d])
- archive the gate 6 complete preflight plan ([#554]) ([efc8629])
- name 0.9.0 as the release with update --notice and of the roadmap steps
  ([#553]) ([799c42d])

### Features

- **pack:** build a bundle as a client plugin with upskill pack ([#563])
  ([#569]) ([553590a])

### Bug Fixes

- **pack:** write the client directories to staging before replacing them
  ([#574]) ([7c6669b]), refs [#570], [#570], [#570], [#570]
- **plugins:** check opencode plugins in opencode.json and repair them on update
  ([#229]) ([#567]) ([89166d3])
- **update:** repeat the session notice for Copilot CLI until update runs
  ([#530]) ([#568]) ([3a5c742])
- **update:** count each item once in the closing summary ([#506]) ([#564])
  ([8f1ec9d])
- **plugins:** ask the Copilot model to tell the user about the notice ([#530])
  ([#562]) ([2bd1967])
- **update:** apply the overlap check to the files of a removed item ([#550])
  ([#560]) ([2b95d8a])
- **add:** refuse a local source path that does not exist ([#557]) ([#558])
  ([0cec753])
- **update:** skip a source that cannot be fetched and continue ([#551])
  ([#555]) ([d70a290])

[0.9.1]: https://github.com/driftsys/upskill/compare/v0.9.0...v0.9.1
[058ac6d]: https://github.com/driftsys/upskill/commit/058ac6d
[#569]: https://github.com/driftsys/upskill/issues/569
[#571]: https://github.com/driftsys/upskill/issues/571
[efc8629]: https://github.com/driftsys/upskill/commit/efc8629
[#554]: https://github.com/driftsys/upskill/issues/554
[799c42d]: https://github.com/driftsys/upskill/commit/799c42d
[#553]: https://github.com/driftsys/upskill/issues/553
[553590a]: https://github.com/driftsys/upskill/commit/553590a
[#563]: https://github.com/driftsys/upskill/issues/563
[7c6669b]: https://github.com/driftsys/upskill/commit/7c6669b
[#574]: https://github.com/driftsys/upskill/issues/574
[#570]: https://github.com/driftsys/upskill/issues/570
[89166d3]: https://github.com/driftsys/upskill/commit/89166d3
[#229]: https://github.com/driftsys/upskill/issues/229
[#567]: https://github.com/driftsys/upskill/issues/567
[3a5c742]: https://github.com/driftsys/upskill/commit/3a5c742
[#530]: https://github.com/driftsys/upskill/issues/530
[#568]: https://github.com/driftsys/upskill/issues/568
[8f1ec9d]: https://github.com/driftsys/upskill/commit/8f1ec9d
[#506]: https://github.com/driftsys/upskill/issues/506
[#564]: https://github.com/driftsys/upskill/issues/564
[2bd1967]: https://github.com/driftsys/upskill/commit/2bd1967
[#562]: https://github.com/driftsys/upskill/issues/562
[2b95d8a]: https://github.com/driftsys/upskill/commit/2b95d8a
[#550]: https://github.com/driftsys/upskill/issues/550
[#560]: https://github.com/driftsys/upskill/issues/560
[0cec753]: https://github.com/driftsys/upskill/commit/0cec753
[#557]: https://github.com/driftsys/upskill/issues/557
[#558]: https://github.com/driftsys/upskill/issues/558
[d70a290]: https://github.com/driftsys/upskill/commit/d70a290
[#551]: https://github.com/driftsys/upskill/issues/551
[#555]: https://github.com/driftsys/upskill/issues/555

## [0.9.0] (2026-11-16)

### Bug Fixes

- **update:** check source overlap across all lockfile sources before the first
  write ([#547]) ([#549]) ([67ec09f])
- protect every source of the run in the overlap check and drop the check of
  excluded items ([#546]) ([5fa6354])
- keep and refresh required_by across sources and for kept items ([#544])
  ([289d8c3])
- check source directories against the output paths of every item of the run
  ([#542]) ([1bc4cc2])
- refuse the installed names ., .. and empty, and count each installed item once
  ([#541]) ([36066f1]), fixes [#495], [#477]
- refuse a recorded file path outside the item layout ([#538]) ([4f0fd92]),
  fixes [#480]
- compare only the executable bits of an unchanged file on update ([#516])
  ([34502cb]), refs [#509], [#509], [#509], [#509]
- **add:** accept items without a schema field ([#467]) ([091c58d])
- restore clean Rust CodeQL extraction ([#462]) ([d49bc35])
- restore updates for historical GitLab source labels ([#257]) ([a58da21])
- restore Rust 1.85 compatibility and enforce MSRV in CI ([#256]) ([a02082e])

### Documentation

- bring AGENTS.md, README.md and the roadmap up to date ([#534]) ([#548])
  ([455c612])
- correct the documentation leftovers of scope reporting ([#543]) ([49569fc])
- **skills:** teach upskill-cli the session notice, support levels and scope
  rules ([#537]) ([9689ddb])
- garden the customization re-steer and add the plugin install recipe ([#535])
  ([50d674c])
- record the documented session-start hook behaviour of Claude Code and Copilot
  CLI ([#528]) ([90286db])
- remove the raw evidence of 28 obsolete trials from main ([#517]) ([84d92cd])
- garden the per-source update prompts design into the records ([#515])
  ([7ea10a6])
- clarify reconciled CodeQL plan archival ([#464]) ([8cc8f04])
- accept the customization architecture baseline ([#455]) ([1a291a7])
- propose separate client representations as the design baseline ([#454])
  ([447f8e6])
- propose a Copilot-local plugin exclusion profile ([#447]) ([70ba65e])
- compare customization delivery policies after Q11b ([#444]) ([438a4e4])
- reconcile Q11 isolation failure and follow-up control ([#427]) ([8869e6a])
- design preflight discovery inventory ([#418]) ([b75454f])
- propose per-client package preservation contract ([#416]) ([69c2e41])
- retain Claude package scope overlap controls ([#414]) ([f6b9c8f])
- reconcile delivery records after slice 1 ([#413]) ([31e3f66])
- retain Codex resume-only attribution ([#411]) ([2ae7a0e])
- retain OpenCode explicit-path free-limit retry ([#408]) ([3db2c5c])
- retain Codex package agent boundary controls ([#407]) ([cb72b2d])
- retain Codex plugin skill update controls ([#406]) ([8a9600c])
- retain Codex resume-only failed positive ([#405]) ([e1a5d1d])
- retain OpenCode explicit-path failed positive ([#404]) ([7adfd65])
- retain OpenCode current-route failures ([#396]) ([2c713db])
- retain bounded Claude rule-hook controls ([#392]) ([8e24629])
- retain Codex reopen and compaction observations ([#389]) ([6a9db90])
- retain Copilot plugin component controls ([#394]) ([3047539])
- retain Claude managed-root controls ([#387]) ([bb986ea])
- retain Q2 Copilot Claude agent reader controls ([#386]) ([78f24f8])
- retain Q1 Copilot Claude rules reader controls ([#385]) ([c4f1329])
- adopt native-first always-on rules delivery ([#398]) ([a9a8ba8])
- propose managed-package customization delivery ([#381]) ([50b7450])
- retain Codex user session lifecycle failures ([#380]) ([a494b82])
- retain OpenCode user configuration rule controls ([#378]) ([8bd7ab7])
- retain Codex user plugin rule controls ([#376]) ([1310939])
- retain four-client shared skill coexistence controls ([#373]) ([d652e7e])
- retain Codex shared skill resource controls ([#371]) ([c26b68b])
- retain Codex native compaction observations ([#370]) ([46f5887])
- retain OpenCode shared skill resource controls ([#367]) ([0f8569e])
- retain unchanged-policy OpenCode path controls ([#365]) ([ae5bf7d])
- retain native OpenCode child permission controls ([#361]) ([b1ef8cc])
- clarify override boundaries and shared skill procedures ([#359]) ([285457d])
- retain native skill coexistence controls ([#357]) ([9bf2888])
- retain native Claude skill-route controls ([#354]) ([f7421eb])
- retain native shared-skill and exclusion controls ([#352]) ([77a594e])
- reconcile shared roots and native capability gates ([#350]) ([2d06a09])
- retain authenticated project plugin controls ([#347]) ([893d714])
- pin Gate 6 profiles and customization reader inventory ([#338]) ([e39c659])
- reconcile customization delivery before Gate 6 activation ([#334]) ([44a5e2f])
- consolidate reference documentation by concern ([#307]) ([f61afbf])
- preserve and reconcile roadmap and updater drafts ([#304]) ([5c628dd])
- decide versioned agent model mappings ([#254]) ([ab6795c])
- plan prioritized agent customization support ([#251]) ([72e198c])
- refactor documentation and add agent customization research ([#250])
  ([b866f5e])

### Features

- add the sources of the upskill hook plugins ([#532]) ([d1e733c])
- **doctor:** mark the Copilot CLI cells as supported after the smoke run
  ([#531]) ([ce58438])
- **doctor:** mark the Claude Code cells as supported after the first smoke run
  ([#529]) ([71baa0a])
- **update:** print a session notice of available updates once ([#526])
  ([2ef9558])
- **doctor:** publish a support level for each client and kind, with a smoke
  test mode ([#525]) ([fa00e33])
- **update:** record source commits and report available updates with --check
  ([#524]) ([0648f02])
- state the scope in every command and write global Copilot content to the
  personal directories ([#523]) ([2f47e42])
- ask one question per source in a terminal update ([#503]) ([b727999])
- keep an edited file of an unchanged item on update ([#502]) ([dbb6504])
- complete an interrupted install or update on the next run ([#490]) ([ac0225e])
- **update:** keep modified files and refuse unowned destinations ([#489])
  ([4a07ca0])
- record owned files in the lockfile and remove only recorded files ([#468])
  ([88e03c4])
- report complete lifecycle preflight conflicts ([#331]) ([4d26d64])
- connect source-backed Codex instruction lifecycle ([#326]) ([eba3dae])
- compile captured Codex instructions with reader contracts ([#323]) ([2c64620])
- complete inactive Gate 5 lifecycle orchestration ([#318]) ([26ab826])
- prepare guarded lifecycle command operations ([#317]) ([6e2978b])
- resolve retained lifecycle rule sources ([#315]) ([01fbe9a])
- bind lifecycle origin and initialize fresh state ([#314]) ([77181b9])
- preview captured lifecycle changes without effects ([#312]) ([aeb9225])
- inspect lifecycle state without effects ([#310]) ([a74350e])
- add guarded lifecycle application ([#305]) ([9843abe])
- guard original-state backups with checkpointed recovery ([#303]) ([faae298])
- reconcile shared outputs with explicit owner contracts ([#302]) ([f54c457])
- record per-owner content and target contracts ([#301]) ([939f808])
- plan complete lifecycle installation upserts ([#300]) ([5cdcd06])
- preflight captured lifecycle selections ([#299]) ([ed4ab8d])
- plan reference-driven shared-owner retirement ([#298]) ([0a9ea99])
- reconcile authoritative lifecycle references ([#297]) ([67326f3])
- bind captured rules to complete lifecycle desired sets ([#296]) ([b01a67d])
- add combined lifecycle state foundation ([#295]) ([ff4671f])
- apply and recover qualified file operations ([#293]) ([a5e28b8])
- model ordered recovery checkpoints ([#280]) ([1367021])
- select explicit file permission policy ([#277]) ([879c077])
- capture qualified source tree evidence ([#275]) ([0b2f60b])
- capture qualified destination observations ([#272]) ([714c4c3]), refs [#269],
  [#270], [#270], [#271], [#269], [#270]
- qualify scope roots and lock independent writers ([#267]) ([8298386])
- compose complete mixed owned artifact plans ([#265]) ([e2ce18e])
- compile captured item outputs ([#262]) ([d886873])
- plan owned whole-file changes ([#261]) ([2964dc3])
- capture strict source manifests ([#260]) ([d170f2b])
- plan owned instruction contribution changes ([#259]) ([2a3c3b5])
- project legacy state without adoption ([#258]) ([f7d36bf])
- **state:** add validated owned artifact records ([#255]) ([250c6ae])
- add owned instruction contribution editor ([#253]) ([4d778ff])
- add customization target profiles and fail-closed capability checks ([#252])
  ([1d86a7b])

### Refactoring

- remove the lifecycle library that no command can reach ([#466]) ([2a4b29e])

[0.9.0]: https://github.com/driftsys/upskill/compare/v0.8.1...v0.9.0
[67ec09f]: https://github.com/driftsys/upskill/commit/67ec09f
[#547]: https://github.com/driftsys/upskill/issues/547
[#549]: https://github.com/driftsys/upskill/issues/549
[5fa6354]: https://github.com/driftsys/upskill/commit/5fa6354
[#546]: https://github.com/driftsys/upskill/issues/546
[289d8c3]: https://github.com/driftsys/upskill/commit/289d8c3
[#544]: https://github.com/driftsys/upskill/issues/544
[1bc4cc2]: https://github.com/driftsys/upskill/commit/1bc4cc2
[#542]: https://github.com/driftsys/upskill/issues/542
[36066f1]: https://github.com/driftsys/upskill/commit/36066f1
[#541]: https://github.com/driftsys/upskill/issues/541
[#495]: https://github.com/driftsys/upskill/issues/495
[#477]: https://github.com/driftsys/upskill/issues/477
[4f0fd92]: https://github.com/driftsys/upskill/commit/4f0fd92
[#538]: https://github.com/driftsys/upskill/issues/538
[#480]: https://github.com/driftsys/upskill/issues/480
[34502cb]: https://github.com/driftsys/upskill/commit/34502cb
[#516]: https://github.com/driftsys/upskill/issues/516
[#509]: https://github.com/driftsys/upskill/issues/509
[091c58d]: https://github.com/driftsys/upskill/commit/091c58d
[#467]: https://github.com/driftsys/upskill/issues/467
[d49bc35]: https://github.com/driftsys/upskill/commit/d49bc35
[#462]: https://github.com/driftsys/upskill/issues/462
[a58da21]: https://github.com/driftsys/upskill/commit/a58da21
[#257]: https://github.com/driftsys/upskill/issues/257
[a02082e]: https://github.com/driftsys/upskill/commit/a02082e
[#256]: https://github.com/driftsys/upskill/issues/256
[455c612]: https://github.com/driftsys/upskill/commit/455c612
[#534]: https://github.com/driftsys/upskill/issues/534
[#548]: https://github.com/driftsys/upskill/issues/548
[49569fc]: https://github.com/driftsys/upskill/commit/49569fc
[#543]: https://github.com/driftsys/upskill/issues/543
[9689ddb]: https://github.com/driftsys/upskill/commit/9689ddb
[#537]: https://github.com/driftsys/upskill/issues/537
[50d674c]: https://github.com/driftsys/upskill/commit/50d674c
[#535]: https://github.com/driftsys/upskill/issues/535
[90286db]: https://github.com/driftsys/upskill/commit/90286db
[#528]: https://github.com/driftsys/upskill/issues/528
[84d92cd]: https://github.com/driftsys/upskill/commit/84d92cd
[#517]: https://github.com/driftsys/upskill/issues/517
[7ea10a6]: https://github.com/driftsys/upskill/commit/7ea10a6
[#515]: https://github.com/driftsys/upskill/issues/515
[8cc8f04]: https://github.com/driftsys/upskill/commit/8cc8f04
[#464]: https://github.com/driftsys/upskill/issues/464
[1a291a7]: https://github.com/driftsys/upskill/commit/1a291a7
[#455]: https://github.com/driftsys/upskill/issues/455
[447f8e6]: https://github.com/driftsys/upskill/commit/447f8e6
[#454]: https://github.com/driftsys/upskill/issues/454
[70ba65e]: https://github.com/driftsys/upskill/commit/70ba65e
[#447]: https://github.com/driftsys/upskill/issues/447
[438a4e4]: https://github.com/driftsys/upskill/commit/438a4e4
[#444]: https://github.com/driftsys/upskill/issues/444
[8869e6a]: https://github.com/driftsys/upskill/commit/8869e6a
[#427]: https://github.com/driftsys/upskill/issues/427
[b75454f]: https://github.com/driftsys/upskill/commit/b75454f
[#418]: https://github.com/driftsys/upskill/issues/418
[69c2e41]: https://github.com/driftsys/upskill/commit/69c2e41
[#416]: https://github.com/driftsys/upskill/issues/416
[f6b9c8f]: https://github.com/driftsys/upskill/commit/f6b9c8f
[#414]: https://github.com/driftsys/upskill/issues/414
[31e3f66]: https://github.com/driftsys/upskill/commit/31e3f66
[#413]: https://github.com/driftsys/upskill/issues/413
[2ae7a0e]: https://github.com/driftsys/upskill/commit/2ae7a0e
[#411]: https://github.com/driftsys/upskill/issues/411
[3db2c5c]: https://github.com/driftsys/upskill/commit/3db2c5c
[#408]: https://github.com/driftsys/upskill/issues/408
[cb72b2d]: https://github.com/driftsys/upskill/commit/cb72b2d
[#407]: https://github.com/driftsys/upskill/issues/407
[8a9600c]: https://github.com/driftsys/upskill/commit/8a9600c
[#406]: https://github.com/driftsys/upskill/issues/406
[e1a5d1d]: https://github.com/driftsys/upskill/commit/e1a5d1d
[#405]: https://github.com/driftsys/upskill/issues/405
[7adfd65]: https://github.com/driftsys/upskill/commit/7adfd65
[#404]: https://github.com/driftsys/upskill/issues/404
[2c713db]: https://github.com/driftsys/upskill/commit/2c713db
[#396]: https://github.com/driftsys/upskill/issues/396
[8e24629]: https://github.com/driftsys/upskill/commit/8e24629
[#392]: https://github.com/driftsys/upskill/issues/392
[6a9db90]: https://github.com/driftsys/upskill/commit/6a9db90
[#389]: https://github.com/driftsys/upskill/issues/389
[3047539]: https://github.com/driftsys/upskill/commit/3047539
[#394]: https://github.com/driftsys/upskill/issues/394
[bb986ea]: https://github.com/driftsys/upskill/commit/bb986ea
[#387]: https://github.com/driftsys/upskill/issues/387
[78f24f8]: https://github.com/driftsys/upskill/commit/78f24f8
[#386]: https://github.com/driftsys/upskill/issues/386
[c4f1329]: https://github.com/driftsys/upskill/commit/c4f1329
[#385]: https://github.com/driftsys/upskill/issues/385
[a9a8ba8]: https://github.com/driftsys/upskill/commit/a9a8ba8
[#398]: https://github.com/driftsys/upskill/issues/398
[50b7450]: https://github.com/driftsys/upskill/commit/50b7450
[#381]: https://github.com/driftsys/upskill/issues/381
[a494b82]: https://github.com/driftsys/upskill/commit/a494b82
[#380]: https://github.com/driftsys/upskill/issues/380
[8bd7ab7]: https://github.com/driftsys/upskill/commit/8bd7ab7
[#378]: https://github.com/driftsys/upskill/issues/378
[1310939]: https://github.com/driftsys/upskill/commit/1310939
[#376]: https://github.com/driftsys/upskill/issues/376
[d652e7e]: https://github.com/driftsys/upskill/commit/d652e7e
[#373]: https://github.com/driftsys/upskill/issues/373
[c26b68b]: https://github.com/driftsys/upskill/commit/c26b68b
[#371]: https://github.com/driftsys/upskill/issues/371
[46f5887]: https://github.com/driftsys/upskill/commit/46f5887
[#370]: https://github.com/driftsys/upskill/issues/370
[0f8569e]: https://github.com/driftsys/upskill/commit/0f8569e
[#367]: https://github.com/driftsys/upskill/issues/367
[ae5bf7d]: https://github.com/driftsys/upskill/commit/ae5bf7d
[#365]: https://github.com/driftsys/upskill/issues/365
[b1ef8cc]: https://github.com/driftsys/upskill/commit/b1ef8cc
[#361]: https://github.com/driftsys/upskill/issues/361
[285457d]: https://github.com/driftsys/upskill/commit/285457d
[#359]: https://github.com/driftsys/upskill/issues/359
[9bf2888]: https://github.com/driftsys/upskill/commit/9bf2888
[#357]: https://github.com/driftsys/upskill/issues/357
[f7421eb]: https://github.com/driftsys/upskill/commit/f7421eb
[#354]: https://github.com/driftsys/upskill/issues/354
[77a594e]: https://github.com/driftsys/upskill/commit/77a594e
[#352]: https://github.com/driftsys/upskill/issues/352
[2d06a09]: https://github.com/driftsys/upskill/commit/2d06a09
[#350]: https://github.com/driftsys/upskill/issues/350
[893d714]: https://github.com/driftsys/upskill/commit/893d714
[#347]: https://github.com/driftsys/upskill/issues/347
[e39c659]: https://github.com/driftsys/upskill/commit/e39c659
[#338]: https://github.com/driftsys/upskill/issues/338
[44a5e2f]: https://github.com/driftsys/upskill/commit/44a5e2f
[#334]: https://github.com/driftsys/upskill/issues/334
[f61afbf]: https://github.com/driftsys/upskill/commit/f61afbf
[#307]: https://github.com/driftsys/upskill/issues/307
[5c628dd]: https://github.com/driftsys/upskill/commit/5c628dd
[#304]: https://github.com/driftsys/upskill/issues/304
[ab6795c]: https://github.com/driftsys/upskill/commit/ab6795c
[#254]: https://github.com/driftsys/upskill/issues/254
[72e198c]: https://github.com/driftsys/upskill/commit/72e198c
[#251]: https://github.com/driftsys/upskill/issues/251
[b866f5e]: https://github.com/driftsys/upskill/commit/b866f5e
[#250]: https://github.com/driftsys/upskill/issues/250
[d1e733c]: https://github.com/driftsys/upskill/commit/d1e733c
[#532]: https://github.com/driftsys/upskill/issues/532
[ce58438]: https://github.com/driftsys/upskill/commit/ce58438
[#531]: https://github.com/driftsys/upskill/issues/531
[71baa0a]: https://github.com/driftsys/upskill/commit/71baa0a
[#529]: https://github.com/driftsys/upskill/issues/529
[2ef9558]: https://github.com/driftsys/upskill/commit/2ef9558
[#526]: https://github.com/driftsys/upskill/issues/526
[fa00e33]: https://github.com/driftsys/upskill/commit/fa00e33
[#525]: https://github.com/driftsys/upskill/issues/525
[0648f02]: https://github.com/driftsys/upskill/commit/0648f02
[#524]: https://github.com/driftsys/upskill/issues/524
[2f47e42]: https://github.com/driftsys/upskill/commit/2f47e42
[#523]: https://github.com/driftsys/upskill/issues/523
[b727999]: https://github.com/driftsys/upskill/commit/b727999
[#503]: https://github.com/driftsys/upskill/issues/503
[dbb6504]: https://github.com/driftsys/upskill/commit/dbb6504
[#502]: https://github.com/driftsys/upskill/issues/502
[ac0225e]: https://github.com/driftsys/upskill/commit/ac0225e
[#490]: https://github.com/driftsys/upskill/issues/490
[4a07ca0]: https://github.com/driftsys/upskill/commit/4a07ca0
[#489]: https://github.com/driftsys/upskill/issues/489
[88e03c4]: https://github.com/driftsys/upskill/commit/88e03c4
[#468]: https://github.com/driftsys/upskill/issues/468
[4d26d64]: https://github.com/driftsys/upskill/commit/4d26d64
[#331]: https://github.com/driftsys/upskill/issues/331
[eba3dae]: https://github.com/driftsys/upskill/commit/eba3dae
[#326]: https://github.com/driftsys/upskill/issues/326
[2c64620]: https://github.com/driftsys/upskill/commit/2c64620
[#323]: https://github.com/driftsys/upskill/issues/323
[26ab826]: https://github.com/driftsys/upskill/commit/26ab826
[#318]: https://github.com/driftsys/upskill/issues/318
[6e2978b]: https://github.com/driftsys/upskill/commit/6e2978b
[#317]: https://github.com/driftsys/upskill/issues/317
[01fbe9a]: https://github.com/driftsys/upskill/commit/01fbe9a
[#315]: https://github.com/driftsys/upskill/issues/315
[77181b9]: https://github.com/driftsys/upskill/commit/77181b9
[#314]: https://github.com/driftsys/upskill/issues/314
[aeb9225]: https://github.com/driftsys/upskill/commit/aeb9225
[#312]: https://github.com/driftsys/upskill/issues/312
[a74350e]: https://github.com/driftsys/upskill/commit/a74350e
[#310]: https://github.com/driftsys/upskill/issues/310
[9843abe]: https://github.com/driftsys/upskill/commit/9843abe
[#305]: https://github.com/driftsys/upskill/issues/305
[faae298]: https://github.com/driftsys/upskill/commit/faae298
[#303]: https://github.com/driftsys/upskill/issues/303
[f54c457]: https://github.com/driftsys/upskill/commit/f54c457
[#302]: https://github.com/driftsys/upskill/issues/302
[939f808]: https://github.com/driftsys/upskill/commit/939f808
[#301]: https://github.com/driftsys/upskill/issues/301
[5cdcd06]: https://github.com/driftsys/upskill/commit/5cdcd06
[#300]: https://github.com/driftsys/upskill/issues/300
[ed4ab8d]: https://github.com/driftsys/upskill/commit/ed4ab8d
[#299]: https://github.com/driftsys/upskill/issues/299
[0a9ea99]: https://github.com/driftsys/upskill/commit/0a9ea99
[#298]: https://github.com/driftsys/upskill/issues/298
[67326f3]: https://github.com/driftsys/upskill/commit/67326f3
[#297]: https://github.com/driftsys/upskill/issues/297
[b01a67d]: https://github.com/driftsys/upskill/commit/b01a67d
[#296]: https://github.com/driftsys/upskill/issues/296
[ff4671f]: https://github.com/driftsys/upskill/commit/ff4671f
[#295]: https://github.com/driftsys/upskill/issues/295
[a5e28b8]: https://github.com/driftsys/upskill/commit/a5e28b8
[#293]: https://github.com/driftsys/upskill/issues/293
[1367021]: https://github.com/driftsys/upskill/commit/1367021
[#280]: https://github.com/driftsys/upskill/issues/280
[879c077]: https://github.com/driftsys/upskill/commit/879c077
[#277]: https://github.com/driftsys/upskill/issues/277
[0b2f60b]: https://github.com/driftsys/upskill/commit/0b2f60b
[#275]: https://github.com/driftsys/upskill/issues/275
[714c4c3]: https://github.com/driftsys/upskill/commit/714c4c3
[#272]: https://github.com/driftsys/upskill/issues/272
[#269]: https://github.com/driftsys/upskill/issues/269
[#270]: https://github.com/driftsys/upskill/issues/270
[#271]: https://github.com/driftsys/upskill/issues/271
[8298386]: https://github.com/driftsys/upskill/commit/8298386
[#267]: https://github.com/driftsys/upskill/issues/267
[e2ce18e]: https://github.com/driftsys/upskill/commit/e2ce18e
[#265]: https://github.com/driftsys/upskill/issues/265
[d886873]: https://github.com/driftsys/upskill/commit/d886873
[#262]: https://github.com/driftsys/upskill/issues/262
[2964dc3]: https://github.com/driftsys/upskill/commit/2964dc3
[#261]: https://github.com/driftsys/upskill/issues/261
[d170f2b]: https://github.com/driftsys/upskill/commit/d170f2b
[#260]: https://github.com/driftsys/upskill/issues/260
[2a3c3b5]: https://github.com/driftsys/upskill/commit/2a3c3b5
[#259]: https://github.com/driftsys/upskill/issues/259
[f7d36bf]: https://github.com/driftsys/upskill/commit/f7d36bf
[#258]: https://github.com/driftsys/upskill/issues/258
[250c6ae]: https://github.com/driftsys/upskill/commit/250c6ae
[#255]: https://github.com/driftsys/upskill/issues/255
[4d778ff]: https://github.com/driftsys/upskill/commit/4d778ff
[#253]: https://github.com/driftsys/upskill/issues/253
[1d86a7b]: https://github.com/driftsys/upskill/commit/1d86a7b
[#252]: https://github.com/driftsys/upskill/issues/252
[2a4b29e]: https://github.com/driftsys/upskill/commit/2a4b29e
[#466]: https://github.com/driftsys/upskill/issues/466

## [0.8.1] (2026-07-05)

### Documentation

- **skills:** fix stale upskill-cli claims (no --bundle flag, full command list)
  ([#235]) ([324aa77])

### Features

- **cli:** consumer-side client filtering via flags and config ([#243])
  ([4810306]), closes [#238]
- **mcp:** doctor surfaces missing/unreadable config for config-write targets
  ([#241]) ([bec4fa6])
- **mcp:** configure MCP servers for Copilot, VS Code, and opencode ([#237])
  ([b0c1d1d])

[0.8.1]: https://github.com/driftsys/upskill/compare/v0.8.0...v0.8.1
[324aa77]: https://github.com/driftsys/upskill/commit/324aa77
[#235]: https://github.com/driftsys/upskill/issues/235
[4810306]: https://github.com/driftsys/upskill/commit/4810306
[#243]: https://github.com/driftsys/upskill/issues/243
[#238]: https://github.com/driftsys/upskill/issues/238
[bec4fa6]: https://github.com/driftsys/upskill/commit/bec4fa6
[#241]: https://github.com/driftsys/upskill/issues/241
[b0c1d1d]: https://github.com/driftsys/upskill/commit/b0c1d1d
[#237]: https://github.com/driftsys/upskill/issues/237

## [0.8.0] (2026-06-10)

### Refactoring

- **source:** replace GitLab-specific source with generic git URL ([96c473a])
- **pipeline:** clone via git config only, drop token injection ([e7c4120])

### Bug Fixes

- **generate:** avoid dprint-core debug panic on multi-line inline code
  ([4a7bd09])

### Documentation

- **adr:** record generic git-url source decision; garden wip ([#234])
  ([1c7fe0c])
- fix stale gitlab mentions from final review ([f46c22f])
- polish generic git-url wording from review ([1916ec1])
- **skills:** drop removed gitlab shorthand from upskill-cli skill ([3a23954])
- describe generic git-url sources, drop gitlab shorthand ([3b70939])
- **wip:** implementation plan for generic git-url source ([f987fa5])
- **wip:** design spec for generic git-url source ([813173b])

### BREAKING CHANGES

- GITHUB_TOKEN / GH_TOKEN / GITLAB_TOKEN / GL_TOKEN and the `gh auth token` /
  `glab auth token` fallbacks are no longer read. Private repositories now
  authenticate through git's own configuration (credential helper, insteadOf, or
  SSH), the same as a manual `git clone`. CI relying on an env-var token must
  configure git credentials instead.

[0.8.0]: https://github.com/driftsys/upskill/compare/v0.7.8...v0.8.0
[96c473a]: https://github.com/driftsys/upskill/commit/96c473a
[e7c4120]: https://github.com/driftsys/upskill/commit/e7c4120
[4a7bd09]: https://github.com/driftsys/upskill/commit/4a7bd09
[1c7fe0c]: https://github.com/driftsys/upskill/commit/1c7fe0c
[#234]: https://github.com/driftsys/upskill/issues/234
[f46c22f]: https://github.com/driftsys/upskill/commit/f46c22f
[1916ec1]: https://github.com/driftsys/upskill/commit/1916ec1
[3a23954]: https://github.com/driftsys/upskill/commit/3a23954
[3b70939]: https://github.com/driftsys/upskill/commit/3b70939
[f987fa5]: https://github.com/driftsys/upskill/commit/f987fa5
[813173b]: https://github.com/driftsys/upskill/commit/813173b

## [0.7.8] (2026-06-10)

### Features

- **bundle:** resolve cross-source bundle requires ([f335d36])
- **source:** support GitLab subgroup paths in install sources ([2ee7780])

[0.7.8]: https://github.com/driftsys/upskill/compare/v0.7.7...v0.7.8
[f335d36]: https://github.com/driftsys/upskill/commit/f335d36
[2ee7780]: https://github.com/driftsys/upskill/commit/2ee7780

## [0.7.7] (2026-06-04)

### Bug Fixes

- **plugin:** use marketplace name for claude/copilot install ref ([#227])
  ([d7dc394])

[0.7.7]: https://github.com/driftsys/upskill/compare/v0.7.6...v0.7.7
[d7dc394]: https://github.com/driftsys/upskill/commit/d7dc394
[#227]: https://github.com/driftsys/upskill/issues/227

## [0.7.6] (2026-06-04)

### Bug Fixes

- **generate:** match percent-encoded resource links; harden walkers ([#203])
  ([90b2fc2])

### Refactoring

- **skills:** rename upskill-using skill to upskill-cli ([2c672c4])

### Documentation

- **spec:** fix broken ADR-0010 relative link in MCP v2 spec ([897cfca])

### Features

- **pipeline:** relocate resources and links when aliasing with --as ([#200])
  ([383e701])

[0.7.6]: https://github.com/driftsys/upskill/compare/v0.7.5...v0.7.6
[90b2fc2]: https://github.com/driftsys/upskill/commit/90b2fc2
[#203]: https://github.com/driftsys/upskill/issues/203
[2c672c4]: https://github.com/driftsys/upskill/commit/2c672c4
[897cfca]: https://github.com/driftsys/upskill/commit/897cfca
[383e701]: https://github.com/driftsys/upskill/commit/383e701
[#200]: https://github.com/driftsys/upskill/issues/200

## [0.7.5] (2026-06-04)

### Refactoring

- **lint:** avoid fabricating empty frontmatter in body-format check ([46efa72])
- **lint:** guard bodyless files; dedupe body-format ATDD fixture ([c17912e])

### Features

- **lint:** add body-format rule using shared canonical_body helper ([6315814])
- **fmt:** format item markdown body via shared canonical_body helper
  ([90af065])

### Documentation

- fmt formats the body; add body-format lint rule ([d83eda6])
- **plan:** implementation plan for fmt formatting the source body ([6b250ee])
- **spec:** correct fmt body-format design for the frontmatter seam ([2d0d41b])
- **spec:** design for fmt formatting the source body ([625c422])

[0.7.5]: https://github.com/driftsys/upskill/compare/v0.7.4...v0.7.5
[46efa72]: https://github.com/driftsys/upskill/commit/46efa72
[c17912e]: https://github.com/driftsys/upskill/commit/c17912e
[6315814]: https://github.com/driftsys/upskill/commit/6315814
[90af065]: https://github.com/driftsys/upskill/commit/90af065
[d83eda6]: https://github.com/driftsys/upskill/commit/d83eda6
[6b250ee]: https://github.com/driftsys/upskill/commit/6b250ee
[2d0d41b]: https://github.com/driftsys/upskill/commit/2d0d41b
[625c422]: https://github.com/driftsys/upskill/commit/625c422

## [0.7.4] (2026-06-03)

### Documentation

- cover MCP server support ([#218]) ([99c70a6])
- cover plugins + co-location, drop ADRs from book nav ([f1e0e5c])
- **recipes:** MCP local-install convention recipe + distilling pattern
  ([4588087])
- **spec:** MCP local-install convention design (v2, docs-only) ([1673d82])
- **mcp:** correct requires-env warning timing and adr index gap ([2d4b651])
- **mcp:** ADR-0010 and format-spec mcps: sub-shape ([fc8d26d])
- **plan:** MCP server support v1 implementation plan ([28e7177])
- **spec:** add MCP server support design ([dcdd8c7])

### Bug Fixes

- **fmt:** canonicalise bundle mcps: key after plugins ([5b71288])
- **cli:** surface failed MCP uninstall, doctor drift exit code, help ordering
  ([f2f7fdd])
- **pipeline:** drop side-effecting MCP unit test; gitignore .mcp.json
  ([621eb92])

### Features

- **lint:** surface mcps validation errors ([a6d9a1a])
- **cli:** report, remove, and doctor-reconcile MCP servers ([5ec551e])
- **pipeline:** configure MCP servers from bundles + record in lockfile
  ([f76bfc0])
- **lockfile:** record MCP servers (LockedMcp + lifecycle) ([1d90c09])
- **ancillary:** .mcp.json config-write fallback for MCP servers ([da6d88e])
- **mcp:** claude mcp add/remove/list shellout ([b5f3e01])
- **model:** validate mcps transport fields ([1ddf52c])
- **model:** add mcps: descriptor types to Bundle ([8e1ce16])

### Refactoring

- **skills:** namespace-prefix item names with upskill- ([f4d723d])
- **plugin:** expose command helpers as pub(crate) ([628c5f8])
- **model:** re-export MCP types from model module ([eded6f5])

[0.7.4]: https://github.com/driftsys/upskill/compare/v0.7.3...v0.7.4
[99c70a6]: https://github.com/driftsys/upskill/commit/99c70a6
[#218]: https://github.com/driftsys/upskill/issues/218
[f1e0e5c]: https://github.com/driftsys/upskill/commit/f1e0e5c
[4588087]: https://github.com/driftsys/upskill/commit/4588087
[1673d82]: https://github.com/driftsys/upskill/commit/1673d82
[2d4b651]: https://github.com/driftsys/upskill/commit/2d4b651
[fc8d26d]: https://github.com/driftsys/upskill/commit/fc8d26d
[28e7177]: https://github.com/driftsys/upskill/commit/28e7177
[dcdd8c7]: https://github.com/driftsys/upskill/commit/dcdd8c7
[5b71288]: https://github.com/driftsys/upskill/commit/5b71288
[f2f7fdd]: https://github.com/driftsys/upskill/commit/f2f7fdd
[621eb92]: https://github.com/driftsys/upskill/commit/621eb92
[a6d9a1a]: https://github.com/driftsys/upskill/commit/a6d9a1a
[5ec551e]: https://github.com/driftsys/upskill/commit/5ec551e
[f76bfc0]: https://github.com/driftsys/upskill/commit/f76bfc0
[1d90c09]: https://github.com/driftsys/upskill/commit/1d90c09
[da6d88e]: https://github.com/driftsys/upskill/commit/da6d88e
[b5f3e01]: https://github.com/driftsys/upskill/commit/b5f3e01
[1ddf52c]: https://github.com/driftsys/upskill/commit/1ddf52c
[8e1ce16]: https://github.com/driftsys/upskill/commit/8e1ce16
[f4d723d]: https://github.com/driftsys/upskill/commit/f4d723d
[628c5f8]: https://github.com/driftsys/upskill/commit/628c5f8
[eded6f5]: https://github.com/driftsys/upskill/commit/eded6f5

## [0.7.2] (2026-06-02)

### Documentation

- **commands:** document supporting-resource copying ([#199]) ([22722a4])
- **plan:** implementation plan for supporting-resource copy ([#199])
  ([ab60837])
- **spec:** design for copying item supporting resources ([#199]) ([494c2bb])

### Bug Fixes

- **pipeline:** skip symlinks in dir walkers to prevent recursion on cycles
  ([#199]) ([28a02d0])
- **pipeline:** address code-review findings ([#199]) ([7df4064])
- **pipeline:** delete resource trees on remove and update-orphan ([#199])
  ([fb555ea])

### Features

- **pipeline:** guard --as against resource-bearing items ([#199]) ([8ff8540])
- **pipeline:** copy item resources and rewrite flat-kind links on install
  ([#199]) ([f65d97f])
- **generate:** rewrite relative resource links for flat kinds ([#199])
  ([103c620])
- **pipeline:** resource base paths and copy helper ([#199]) ([3baf08f])
- **pipeline:** enumerate item supporting resources ([#199]) ([d5a8377])

[0.7.2]: https://github.com/driftsys/upskill/compare/v0.7.1...v0.7.2
[22722a4]: https://github.com/driftsys/upskill/commit/22722a4
[#199]: https://github.com/driftsys/upskill/issues/199
[ab60837]: https://github.com/driftsys/upskill/commit/ab60837
[494c2bb]: https://github.com/driftsys/upskill/commit/494c2bb
[28a02d0]: https://github.com/driftsys/upskill/commit/28a02d0
[7df4064]: https://github.com/driftsys/upskill/commit/7df4064
[fb555ea]: https://github.com/driftsys/upskill/commit/fb555ea
[8ff8540]: https://github.com/driftsys/upskill/commit/8ff8540
[f65d97f]: https://github.com/driftsys/upskill/commit/f65d97f
[103c620]: https://github.com/driftsys/upskill/commit/103c620
[3baf08f]: https://github.com/driftsys/upskill/commit/3baf08f
[d5a8377]: https://github.com/driftsys/upskill/commit/d5a8377

## [0.7.1] (2026-05-30)

### Bug Fixes

- **update:** re-resolve bundle sources in dry-run; guard empty sources ([#196])
  ([24a8965])

[0.7.1]: https://github.com/driftsys/upskill/compare/v0.7.0...v0.7.1
[24a8965]: https://github.com/driftsys/upskill/commit/24a8965
[#196]: https://github.com/driftsys/upskill/issues/196

## [0.7.0] (2026-05-24)

### Bug Fixes

- isolate HOME in all integration tests to prevent writes to real $HOME
  ([c195555]), closes [#193]
- P0 baseline bugs — path traversal, atomic writes, search hint ([#189])
  ([71104b2]), closes [#177], closes #178, closes #179

### Refactoring

- extract pipeline/install.rs ([fa111e4]), refs [#180]
- extract pipeline/lifecycle.rs ([23c81b2]), refs [#180]
- extract pipeline/output.rs ([2d28326]), refs [#180]
- extract pipeline/git.rs ([62249df]), refs [#180]
- extract pipeline/discovery.rs ([42dcca4]), refs [#180]
- extract pipeline/hash.rs ([274749b]), refs [#180]
- extract pipeline/report.rs ([d657a92]), refs [#180]
- scaffold pipeline/ module directory ([de0018b]), refs [#180]
- P1 batch 2 — unify install, docs fixes, UX hints ([b97d7d7]), closes [#181],
  closes #187, closes #188

### Features

- P1 batch 3 — CLI discoverability, skill output contracts ([67e8eef]), closes
  [#184], closes #186

[0.7.0]: https://github.com/driftsys/upskill/compare/v0.6.4...v0.7.0
[c195555]: https://github.com/driftsys/upskill/commit/c195555
[#193]: https://github.com/driftsys/upskill/issues/193
[71104b2]: https://github.com/driftsys/upskill/commit/71104b2
[#189]: https://github.com/driftsys/upskill/issues/189
[#177]: https://github.com/driftsys/upskill/issues/177
[fa111e4]: https://github.com/driftsys/upskill/commit/fa111e4
[#180]: https://github.com/driftsys/upskill/issues/180
[23c81b2]: https://github.com/driftsys/upskill/commit/23c81b2
[2d28326]: https://github.com/driftsys/upskill/commit/2d28326
[62249df]: https://github.com/driftsys/upskill/commit/62249df
[42dcca4]: https://github.com/driftsys/upskill/commit/42dcca4
[274749b]: https://github.com/driftsys/upskill/commit/274749b
[d657a92]: https://github.com/driftsys/upskill/commit/d657a92
[de0018b]: https://github.com/driftsys/upskill/commit/de0018b
[b97d7d7]: https://github.com/driftsys/upskill/commit/b97d7d7
[#181]: https://github.com/driftsys/upskill/issues/181
[67e8eef]: https://github.com/driftsys/upskill/commit/67e8eef
[#184]: https://github.com/driftsys/upskill/issues/184

## [0.6.4] (2026-05-24)

### Documentation

- **spec:** add design for comment-preserving fmt ([#169]) ([59c0e7a])

### Features

- multi-registry search with local index ([#175]) ([91a64d4]), closes [#63]
- item conflict resolution and source locking ([#174]) ([499393c])
- upgrade UX — orphan removal, clean-and-regenerate, interactive confirm
  ([#172]) ([801cb95])
- **model:** extend bundle plugins schema with instructions-only and
  config-write modes ([#171]) ([a851308])

### Bug Fixes

- **fmt:** comment-preserving YAML key reordering ([#169]) ([1297202])

[0.6.4]: https://github.com/driftsys/upskill/compare/v0.6.3...v0.6.4
[59c0e7a]: https://github.com/driftsys/upskill/commit/59c0e7a
[#169]: https://github.com/driftsys/upskill/issues/169
[91a64d4]: https://github.com/driftsys/upskill/commit/91a64d4
[#175]: https://github.com/driftsys/upskill/issues/175
[#63]: https://github.com/driftsys/upskill/issues/63
[499393c]: https://github.com/driftsys/upskill/commit/499393c
[#174]: https://github.com/driftsys/upskill/issues/174
[801cb95]: https://github.com/driftsys/upskill/commit/801cb95
[#172]: https://github.com/driftsys/upskill/issues/172
[a851308]: https://github.com/driftsys/upskill/commit/a851308
[#171]: https://github.com/driftsys/upskill/issues/171
[1297202]: https://github.com/driftsys/upskill/commit/1297202

## [0.6.3] (2026-05-22)

### Features

- **skills:** add writing-skill-bundles skill ([7f46b4c])

### Refactoring

- **skills:** rename prompt-engineering skill to prompt-design ([0a2a83a])

### Documentation

- **skill:** update using-upskill doctor section with plugin reconciliation
  ([3cb96db])
- **readme:** add CI, crates.io, and version tag badges ([bbd91b0])

[0.6.3]: https://github.com/driftsys/upskill/compare/v0.6.2...v0.6.3
[7f46b4c]: https://github.com/driftsys/upskill/commit/7f46b4c
[0a2a83a]: https://github.com/driftsys/upskill/commit/0a2a83a
[3cb96db]: https://github.com/driftsys/upskill/commit/3cb96db
[bbd91b0]: https://github.com/driftsys/upskill/commit/bbd91b0

## [0.6.2] (2026-05-22)

### Features

- **doctor:** plugin reconciliation — report missing/skipped plugins ([#151])
  ([8fc9944])
- **bundle:** add copilot: plugin descriptor for GitHub Copilot CLI ([20a4079]),
  closes [#158]
- **fetch:** use sparse clone for subfolder installs ([994d121]), closes [#60]
- **pipeline:** bundle-by-name discovery for upskill add ([#160]) ([d5be7fb])
- Windows support — USERPROFILE fallback + CI matrix ([#157]) ([a88b010])

### Documentation

- **doctor:** document plugin reconciliation in commands, spec, and format-spec
  ([b62a2ee])
- fix documentation gaps from PR review ([#157], [#160], [#166]) ([4f8b36d])

### Bug Fixes

- **doctor:** detect Windows cmd.exe 'is not recognized' via stderr ([80d09fd])
- **doctor:** cross-platform fake CLI in tests (Windows .bat + correct PATH sep)
  ([ba05f4f])
- **install:** detect items in sibling-layout registries ([79b4f4b]), closes
  [#161]
- use --initial-branch=main for bare repos in tests ([c255d60])
- **fetch:** ensure test repo uses deterministic branch name ([32332b6])
- **lint:** discover entrypoints when pointing at an item directory ([ee20d09]),
  closes [#159]

[0.6.2]: https://github.com/driftsys/upskill/compare/v0.6.1...v0.6.2
[8fc9944]: https://github.com/driftsys/upskill/commit/8fc9944
[#151]: https://github.com/driftsys/upskill/issues/151
[20a4079]: https://github.com/driftsys/upskill/commit/20a4079
[#158]: https://github.com/driftsys/upskill/issues/158
[994d121]: https://github.com/driftsys/upskill/commit/994d121
[#60]: https://github.com/driftsys/upskill/issues/60
[d5be7fb]: https://github.com/driftsys/upskill/commit/d5be7fb
[#160]: https://github.com/driftsys/upskill/issues/160
[a88b010]: https://github.com/driftsys/upskill/commit/a88b010
[#157]: https://github.com/driftsys/upskill/issues/157
[b62a2ee]: https://github.com/driftsys/upskill/commit/b62a2ee
[4f8b36d]: https://github.com/driftsys/upskill/commit/4f8b36d
[#166]: https://github.com/driftsys/upskill/issues/166
[80d09fd]: https://github.com/driftsys/upskill/commit/80d09fd
[ba05f4f]: https://github.com/driftsys/upskill/commit/ba05f4f
[79b4f4b]: https://github.com/driftsys/upskill/commit/79b4f4b
[#161]: https://github.com/driftsys/upskill/issues/161
[c255d60]: https://github.com/driftsys/upskill/commit/c255d60
[32332b6]: https://github.com/driftsys/upskill/commit/32332b6
[ee20d09]: https://github.com/driftsys/upskill/commit/ee20d09
[#159]: https://github.com/driftsys/upskill/issues/159

## [0.6.1] (2026-05-22)

### Documentation

- ADR-0008 plugin install shellout + format-spec §3.7 plugins ([#153])
  ([13bbabb]), closes [#152]

### Features

- **plugin:** add src/plugin.rs client CLI shellout module ([#155]) ([4a2e927]),
  closes 148

* feat(plugin): add src/plugin.rs client CLI shellout module

New module implementing the plugin install/uninstall surface per ADR-0008.
Shells out to native client CLIs:

- claude plugin marketplace add + claude plugin install --scope
- code --install-extension / --uninstall-extension
- opencode plugin / plugin remove

Key design:

- PluginOutcome enum: Success | CliNotFound | Failed
- PluginScope enum: Project | User (maps to claude --scope flag)
- is_cli_available() presence detection via ErrorKind::NotFound
- No new dependencies (std::process::Command only)
- Never writes to stdout/stderr (presentation in main.rs)

Tests cover:

- Scope flag mapping
- CLI availability detection (true for sh, false for nonexistent)
- CliNotFound path for all three clients
- Success/failure outcome from run_command (true/false binaries)
- Predicate methods on PluginOutcome, 149

* feat(pipeline): wire plugin install into install_with_lockfile

Add LockedPlugin struct to lockfile schema with upsert/remove methods. Wire
plugin shellout into install_with_lockfile via install_plugins_from_bundles
orchestrator. Only successful installs are recorded in the lockfile;
CLI-not-found and failures are reported to the user via structured PluginResult
entries., [#150]

- **bundle:** add plugins: map to Bundle schema with typed descriptors ([#154])
  ([8b6deeb]), closes [#148]

[0.6.1]: https://github.com/driftsys/upskill/compare/v0.6.0...v0.6.1
[13bbabb]: https://github.com/driftsys/upskill/commit/13bbabb
[#153]: https://github.com/driftsys/upskill/issues/153
[#152]: https://github.com/driftsys/upskill/issues/152
[4a2e927]: https://github.com/driftsys/upskill/commit/4a2e927
[#155]: https://github.com/driftsys/upskill/issues/155
[#150]: https://github.com/driftsys/upskill/issues/150
[8b6deeb]: https://github.com/driftsys/upskill/commit/8b6deeb
[#154]: https://github.com/driftsys/upskill/issues/154
[#148]: https://github.com/driftsys/upskill/issues/148

## [0.6.0] (2026-05-21)

### Documentation

- **agents:** list just book / just book-serve in AGENTS.md ([913450e])
- refactor source-registry layout page into an Upskill conventions doc
  ([ca09ef2])
- surface source-registry layout in a Conventions annexe ([32e6f93])

### Features

- **skills:** add v0.1 prompt-engineering meta-skills bundle ([b597100])

### Refactoring

- **bundle:** switch bundle manifest format to pure YAML (.bundle.yaml)
  ([b1d8573])

[0.6.0]: https://github.com/driftsys/upskill/compare/v0.5.1...v0.6.0
[913450e]: https://github.com/driftsys/upskill/commit/913450e
[ca09ef2]: https://github.com/driftsys/upskill/commit/ca09ef2
[32e6f93]: https://github.com/driftsys/upskill/commit/32e6f93
[b597100]: https://github.com/driftsys/upskill/commit/b597100
[b1d8573]: https://github.com/driftsys/upskill/commit/b1d8573

## [0.5.1] (2026-05-21)

### Documentation

- document recommended skills/ source-registry layout ([87e437f])

[0.5.1]: https://github.com/driftsys/upskill/compare/v0.5.0...v0.5.1
[87e437f]: https://github.com/driftsys/upskill/commit/87e437f

## [0.5.0] (2026-05-20)

### Refactoring

- **registry:** remove git-native registry feature ([#141]) ([870dd21])

### Documentation

- reconcile ADR-0003 and registry spec/plan with code ([038c977])

[0.5.0]: https://github.com/driftsys/upskill/compare/v0.4.2...v0.5.0
[870dd21]: https://github.com/driftsys/upskill/commit/870dd21
[#141]: https://github.com/driftsys/upskill/issues/141
[038c977]: https://github.com/driftsys/upskill/commit/038c977

## [0.4.2] (2026-05-20)

### Features

- **registry:** git-native registry standard ([#63]) ([711a241])

### Documentation

- drop unimplemented bundle-name source form from spec ([#139]) ([9cffdeb])

[0.4.2]: https://github.com/driftsys/upskill/compare/v0.4.1...v0.4.2
[711a241]: https://github.com/driftsys/upskill/commit/711a241
[#63]: https://github.com/driftsys/upskill/issues/63
[9cffdeb]: https://github.com/driftsys/upskill/commit/9cffdeb
[#139]: https://github.com/driftsys/upskill/issues/139

## 0.4.1 (2026-05-16)

### Bug Fixes

- install.sh resolves install dir without requiring HOME (#136) (9daeaca)

## 0.4.0 (2026-05-16)

### Features

- curl|sh installer and release workflow (#135) (d9c4c01)
- **layout:** flat item layout — drop kind subdirectories (#134) (5d46dc6)

## [0.3.1] (2026-05-05)

### Documentation

- strike §4.2, simplify lockfile to one shape in two locations ([94efa95]),
  closes 110.

Following the `npx skills` reference model: the lockfile is the same shape
(`.upskill-lock.json`, `schema: 1`) regardless of scope. It just lives in
`<cwd>/` for project scope or `$HOME/` for global scope. No need for a separate
`~/.upskill/installed.json` aggregator.

### Features

- **cli:** implement [items...] subset filter on add ([#132]) ([b8ea586]),
  closes [#124]
- **cli:** UX polish bundle — confirm, progress, timeout, signal, short flags
  ([#131]) ([bdac6c3]), closes [#118]
- **cli:** --json output for list and doctor ([#128]) ([424f180]), closes [#114]
- **cli:** generate man pages via clap_mangen ([#127]) ([b69d339]), closes
  [#117]
- **cli:** add -q/--quiet global flag ([cef9dde]), closes [#115]
- **help:** add bug-report URL, examples per subcommand, drop ADR refs
  ([b5ea91c]), closes 116.

clig.dev §Help findings:

- **Bug-report URL** — top-level `upskill --help` now ends with a
  `DOCUMENTATION:` and `REPORT BUGS:` block via clap's `after_help`.
- **Examples per subcommand** — every subcommand's `--help` now shows an
  `EXAMPLES:` section with 2–6 representative invocations. Covers

  add/remove/update/list/doctor/search/lint/fmt/new.
- **ADR refs out of help text** — five doc comments referenced ADR-0003/0004 or
  `format-spec §`. End users don't have those documents loaded; trimmed to
  user-facing prose. ADRs remain the source of truth in `docs/adr/` for
  contributors.
- **style:** color output with clig.dev disable chain ([7aa1608]), closes 108.

Adds the universal palette and the five-signal disable chain promised by spec
§6.2 / §6.3. Previously `NO_COLOR` was listed in the spec but no color logic
existed at all — the test asserting it gave false confidence.

## Color crate

`colored = "3"` — one new dep, idiomatic API. Auto-detects TTY via the crate's
defaults; the disable chain wraps that with explicit overrides.

## Disable chain (clig.dev)

In `src/style.rs::init()`, applied in order:

1. `--no-color` flag (CLI)
2. `NO_COLOR` env var (non-empty)
3. `UPSKILL_NO_COLOR` env var (app-specific override)
4.

`TERM=dumb` 5. `!isatty(target)` — handled by `colored` defaults

`FORCE_COLOR` (or `CLICOLOR_FORCE`) re-enables color even when piped.

## Universal palette

Applied across all 9 commands' output:

- **red bold** — error labels, missing outputs in `doctor`, error severity in
  `lint`
- **yellow** — warnings, `would change` in `update --dry-run`, `formatted:` in
  `fmt`, hash drift in `doctor`
- **green** — `Installed`, `Removed`, `updated`, `scaffolded`, `doctor: clean`
- **dim/gray** — secondary info: source labels, kind labels, paths,
  descriptions, orphan reasons
- **bold** — primary identifiers: item names, file paths, bundle names

## Centralised error printing

New `print_error(...)` and `print_error_chain(...)` helpers replace 18 direct
`eprintln!("error: ...")` sites with a uniform red-bold label shape, while
keeping the same plain text under disable.

## Tests

- 6 unit tests in `src/style.rs` exhaustively cover the disable chain with env
  var precedence (`NO_COLOR`, `UPSKILL_NO_COLOR`, `TERM=dumb`, `FORCE_COLOR`,
  empty-`NO_COLOR`-doesn't-disable).
- 6 ATDD tests in `tests/cli_ci_mode.rs` (was the misleading single-test file)
  pin the contract through the actual binary:
  - `NO_COLOR` env strips ANSI
  -
  `--no-color` flag strips ANSI
  - `UPSKILL_NO_COLOR` strips ANSI
  -
  `TERM=dumb` strips ANSI
  - piped output strips ANSI by default (no FORCE override)
  - `FORCE_COLOR=1` re-enables ANSI even when piped
- **scope:** -p/--project flag, auto-fallback, positive --global tests
  ([ff92224]), closes 109.

Completes the partial `--global` implementation. Before: `-g` was wired to
`install_target(global: bool)` but no positive integration test proved it wrote
to `$HOME`. Behind: spec §2.1 promised auto-fallback to global when `cwd` is not
in a git repo, and `-p/--project` as an explicit override (parity with
`npx skills update -p`). Neither was implemented.

- **cli:** --version flag and HTTPS_PROXY support in search ([f607955]), closes
  [#106], #107.

`--version` / `-V` now prints `upskill <version>` to stdout and exits 0, via
clap's `#[command(version)]` reading the package version. Two integration tests
pin the contract.

`search` now configures `ureq` with `HTTPS_PROXY` (or lowercase `https_proxy`)
so corporate users can reach skills.sh through their proxy. `git`/`gh`/`glab`
already honor proxy env vars implicitly; this closes the gap for the only `ureq`
call site. NO_PROXY host bypass is not implemented — corporate users with
host-specific exclusions should configure that at the system level.

[0.3.1]: https://github.com/driftsys/upskill/compare/v0.3.0...v0.3.1
[94efa95]: https://github.com/driftsys/upskill/commit/94efa95
[b8ea586]: https://github.com/driftsys/upskill/commit/b8ea586
[#132]: https://github.com/driftsys/upskill/issues/132
[#124]: https://github.com/driftsys/upskill/issues/124
[bdac6c3]: https://github.com/driftsys/upskill/commit/bdac6c3
[#131]: https://github.com/driftsys/upskill/issues/131
[#118]: https://github.com/driftsys/upskill/issues/118
[424f180]: https://github.com/driftsys/upskill/commit/424f180
[#128]: https://github.com/driftsys/upskill/issues/128
[#114]: https://github.com/driftsys/upskill/issues/114
[b69d339]: https://github.com/driftsys/upskill/commit/b69d339
[#127]: https://github.com/driftsys/upskill/issues/127
[#117]: https://github.com/driftsys/upskill/issues/117
[cef9dde]: https://github.com/driftsys/upskill/commit/cef9dde
[#115]: https://github.com/driftsys/upskill/issues/115
[b5ea91c]: https://github.com/driftsys/upskill/commit/b5ea91c
[7aa1608]: https://github.com/driftsys/upskill/commit/7aa1608
[ff92224]: https://github.com/driftsys/upskill/commit/ff92224
[f607955]: https://github.com/driftsys/upskill/commit/f607955
[#106]: https://github.com/driftsys/upskill/issues/106

## [0.3.0] (2026-05-02)

### Refactoring

- drop pre-1.0 back-compat shims and rename lockfile module ([81a2dda])

### Documentation

- **book:** make book standalone, drop v0.1 migration mentions ([f85ad3d])
- **book:** restructure as user-focused book; architecture → ADR-0000
  ([f8e4d5e])

[0.3.0]: https://github.com/driftsys/upskill/compare/v0.2.0...v0.3.0
[81a2dda]: https://github.com/driftsys/upskill/commit/81a2dda
[f85ad3d]: https://github.com/driftsys/upskill/commit/f85ad3d
[f8e4d5e]: https://github.com/driftsys/upskill/commit/f8e4d5e

## [0.2.0] (2026-05-02)

### Features

- **new:** scaffold new rule / skill / agent items ([#98]) ([8bb4687])
- **fmt:** canonicalise YAML frontmatter in SSOT files ([#97]) ([a7c259b])
- **lint:** implement `upskill lint` with five rules ([#96]) ([ac64b54])
- **list:** implement `upskill list` over schema-2 lockfile ([#95]) ([e364042])
- **bundle:** resolve and install bundles end-to-end ([#94]) ([f139e26])
- **bundle:** parse schema and discover *.bundle.md files ([#93]) ([e810f1b])
- **cli:** implement `upskill doctor` consistency check ([#92]) ([28e6ef8])
- **cli:** implement `upskill update` with --dry-run ([#91]) ([20b93fc])
- **cli:** implement `upskill remove` over schema-2 lockfile ([#90]) ([3abcb31])
- **cli:** replace v0.1 add wholesale with v0.2 pipeline as default ([#89])
  ([afba448])
- **pipeline:** inject GITHUB_TOKEN/GITLAB_TOKEN into clone URLs ([#88])
  ([89c7770])
- **ancillary:** register .github/instructions in .vscode/settings.json ([#87])
  ([29d3a27])
- **ancillary:** register opencode rules glob in opencode.json ([#86])
  ([63a9f82])
- **ancillary:** create CLAUDE.md bridge after pipeline install ([#85])
  ([a7e8c6c])
- **pipeline:** wire GitLab fetch through install_from_source ([#84])
  ([8092576])
- **model:** promote audience to top-level field per format-spec §3.1 ([#83])
  ([b2f9cc4])
- **lockfile:** in-place v0.1 → v0.2 lockfile migration on first load ([#82])
  ([f0e449d])
- **lockfile:** write schema-2 .upskill-lock.json after pipeline install
  ([7dd7993])
- **cli:** hidden --pipeline flag on add routes to v0.2 pipeline ([0c1ccf2])
- **pipeline:** install_from_source dispatches over InstallSource ([06fd667])
- **pipeline:** install local SSOT to per-client output on disk ([e64a090])
- **generate:** extend pipeline to agents with mode/tools/preload-skills
  ([76d06a0])
- **generate:** extend pipeline to rules with path-scoping ([36e7573])
- **generate:** add skills generation pipeline for Claude/Copilot/opencode
  ([268e8b8])
- **parse:** add YAML frontmatter parser ([5b46368])
- **model:** add SSOT data model for rules, skills, agents ([13f7513])

### Bug Fixes

- **generate:** drop unmapped capabilities from copilot agent tools ([96ef485])
- **generate:** always emit name: in rule and agent frontmatter ([b40e2bc])
- **generate:** correct opencode agent frontmatter to use permission map
  ([b59bf82])

### Documentation

- align book + AGENTS with .upskill-lock.json (post-[#75] / [#76] cleanup)
  ([0f779d4])
- **format-spec:** apply review findings — consistency, scope, balance
  ([56b2998])
- rewrite book to v0.2 model and refresh AGENTS/README ([ac63989])
- align book with v0.2 ADRs and rename umbrella ADRs ([4f66a71])
- address review on doc-reconciliation PR ([ef74751])
- copilot tool mapping is strict ([15029b5])
- reconcile opencode agent format with permission map ([d0440bb])
- opencode rules generate to .agents/rules/ ([1a6b290])
- add .upskill.lock per-project state design ([54bdfcd])
- clarify SSOT lives in source registry only ([7b6cee4])
- **adr:** add ADR-0005 vercel skills.sh interop ([d5cda00])
- **adr:** add ADR-0004 cli surface ([0af10f4])
- **adr:** add ADR-0003 generation pipeline ([295b589])
- **adr:** add ADR-0002 portable content format ([039e412])
- **adr:** record v0.2 architectural reset decision (ADR-0001) ([f0d068d])
- add portable format spec for AI-assistance content ([c016d65])
- **agents:** merge repo conventions into AGENTS.md, add CLAUDE.md import
  ([466895e])

### Refactoring

- **adr:** slim ADR-0001 to umbrella scope ([9895672])

[0.2.0]: https://github.com/driftsys/upskill/compare/v0.1.0...v0.2.0
[8bb4687]: https://github.com/driftsys/upskill/commit/8bb4687
[#98]: https://github.com/driftsys/upskill/issues/98
[a7c259b]: https://github.com/driftsys/upskill/commit/a7c259b
[#97]: https://github.com/driftsys/upskill/issues/97
[ac64b54]: https://github.com/driftsys/upskill/commit/ac64b54
[#96]: https://github.com/driftsys/upskill/issues/96
[e364042]: https://github.com/driftsys/upskill/commit/e364042
[#95]: https://github.com/driftsys/upskill/issues/95
[f139e26]: https://github.com/driftsys/upskill/commit/f139e26
[#94]: https://github.com/driftsys/upskill/issues/94
[e810f1b]: https://github.com/driftsys/upskill/commit/e810f1b
[#93]: https://github.com/driftsys/upskill/issues/93
[28e6ef8]: https://github.com/driftsys/upskill/commit/28e6ef8
[#92]: https://github.com/driftsys/upskill/issues/92
[20b93fc]: https://github.com/driftsys/upskill/commit/20b93fc
[#91]: https://github.com/driftsys/upskill/issues/91
[3abcb31]: https://github.com/driftsys/upskill/commit/3abcb31
[#90]: https://github.com/driftsys/upskill/issues/90
[afba448]: https://github.com/driftsys/upskill/commit/afba448
[#89]: https://github.com/driftsys/upskill/issues/89
[89c7770]: https://github.com/driftsys/upskill/commit/89c7770
[#88]: https://github.com/driftsys/upskill/issues/88
[29d3a27]: https://github.com/driftsys/upskill/commit/29d3a27
[#87]: https://github.com/driftsys/upskill/issues/87
[63a9f82]: https://github.com/driftsys/upskill/commit/63a9f82
[#86]: https://github.com/driftsys/upskill/issues/86
[a7e8c6c]: https://github.com/driftsys/upskill/commit/a7e8c6c
[#85]: https://github.com/driftsys/upskill/issues/85
[8092576]: https://github.com/driftsys/upskill/commit/8092576
[#84]: https://github.com/driftsys/upskill/issues/84
[b2f9cc4]: https://github.com/driftsys/upskill/commit/b2f9cc4
[#83]: https://github.com/driftsys/upskill/issues/83
[f0e449d]: https://github.com/driftsys/upskill/commit/f0e449d
[#82]: https://github.com/driftsys/upskill/issues/82
[7dd7993]: https://github.com/driftsys/upskill/commit/7dd7993
[0c1ccf2]: https://github.com/driftsys/upskill/commit/0c1ccf2
[06fd667]: https://github.com/driftsys/upskill/commit/06fd667
[e64a090]: https://github.com/driftsys/upskill/commit/e64a090
[76d06a0]: https://github.com/driftsys/upskill/commit/76d06a0
[36e7573]: https://github.com/driftsys/upskill/commit/36e7573
[268e8b8]: https://github.com/driftsys/upskill/commit/268e8b8
[5b46368]: https://github.com/driftsys/upskill/commit/5b46368
[13f7513]: https://github.com/driftsys/upskill/commit/13f7513
[96ef485]: https://github.com/driftsys/upskill/commit/96ef485
[b40e2bc]: https://github.com/driftsys/upskill/commit/b40e2bc
[b59bf82]: https://github.com/driftsys/upskill/commit/b59bf82
[0f779d4]: https://github.com/driftsys/upskill/commit/0f779d4
[#75]: https://github.com/driftsys/upskill/issues/75
[#76]: https://github.com/driftsys/upskill/issues/76
[56b2998]: https://github.com/driftsys/upskill/commit/56b2998
[ac63989]: https://github.com/driftsys/upskill/commit/ac63989
[4f66a71]: https://github.com/driftsys/upskill/commit/4f66a71
[ef74751]: https://github.com/driftsys/upskill/commit/ef74751
[15029b5]: https://github.com/driftsys/upskill/commit/15029b5
[d0440bb]: https://github.com/driftsys/upskill/commit/d0440bb
[1a6b290]: https://github.com/driftsys/upskill/commit/1a6b290
[54bdfcd]: https://github.com/driftsys/upskill/commit/54bdfcd
[7b6cee4]: https://github.com/driftsys/upskill/commit/7b6cee4
[d5cda00]: https://github.com/driftsys/upskill/commit/d5cda00
[0af10f4]: https://github.com/driftsys/upskill/commit/0af10f4
[295b589]: https://github.com/driftsys/upskill/commit/295b589
[039e412]: https://github.com/driftsys/upskill/commit/039e412
[f0d068d]: https://github.com/driftsys/upskill/commit/f0d068d
[c016d65]: https://github.com/driftsys/upskill/commit/c016d65
[466895e]: https://github.com/driftsys/upskill/commit/466895e
[9895672]: https://github.com/driftsys/upskill/commit/9895672
