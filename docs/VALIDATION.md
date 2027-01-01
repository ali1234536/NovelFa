# NovelFa 0.2.0-beta.2 validation

## Checks completed in the Linux build environment

| Check | Observed result |
| --- | --- |
| Rust library tests | 7 passed. Covers beta 1 migration, transaction rollback, persistence, trash and restore, range bounds, independent snapshot reopen, seeding, cover cache, invalid inputs, path handling and numeric ordering. |
| Svelte and TypeScript | 0 errors. 148 Svelte compatibility deprecation warnings remain. |
| Vite | Production build generated separate reader, PDF.js and worker assets. |
| Chromium with the Rust probe | Library and reader smoke suite passed. Includes EPUB images, navigation, search and sanitization, TXT scroll restore, PDF and CBZ navigation, collections, selection, trash, stats, ZIP, DOCX, FB2, Markdown, inline footnotes, custom font, PDF thumbnail, note, highlight, quote PNG, password retry, range loading and search, JSON export and v28 record merge. The fixture with an inline handler produces an expected CSP console refusal. |
| Roadmap | Desktop and narrow layouts, filters, expand and collapse tested at 1280 and 390 pixels. |
| Windows target | Rust x86_64-pc-windows-gnu release built. PE subsystem and DLL imports inspected. |
| Native Windows runtime | Pending. No Windows session was available on the build machine. |

## Catalog benchmark

The release example builds a disposable SQLite library with 500 synthetic books and 100 chapters per book. It compares beta 1's list query and JSON serialization against the new library request on the same database. It warms twice and alternates order over 11 measured runs. No browser, IPC, disk extraction or real Windows boot is timed. The record containing the list timing can change response length by several bytes.

| Run | Beta 1 | Beta 2 |
| --- | ---: | ---: |
| Payload, bytes | 3,632,412 | about 89,940 |
| Median, earlier development run | 212.010 ms | 5.862 ms |
| Median, final build while other jobs ran | 349.285 ms | 22.637 ms |
| Median, final build with build jobs stopped | 128.695 ms | 5.983 ms |

The payload shrank by about 97.5%. A time measured here is not a Windows launch prediction. No subsecond launch is claimed.

## Windows acceptance checklist

- [ ] Use disposable Windows 10 and 11 x64 profiles. Record CPU, storage type, memory, WebView2 version and display scale.
- [ ] Extract both releases into separate folders. Preserve an untouched backup of beta 1 data. Use a fresh copy of the same library before each version's test series.
- [ ] Test an empty profile, the five bundled books, a large PDF, and 500 books. Separate first launch, first launch after reboot and repeat launch. Capture 10 samples per comparison condition, median and p90. Record click, first visible window, first selectable library card and last visible cover individually. Compare the app help times with the recording.
- [ ] Check the UI at 100%, 125%, 150% and 200% scaling. Test keyboard navigation, direct file and folder selection, drag and drop, mixed direction strings, missing WebView2 and no internet.
- [ ] Verify the quote PNG and JSON save prompts in the actual WebView2 shell. Confirm local voices are available before trying offline reading. Check proper cancellation and no saved PDF password.
- [ ] Open a beta 1 database with marks and mixed formats. Create a snapshot, close the app, and restore the snapshot into an isolated profile. Check data after restart and confirm originals are untouched. Test low disk space, truncated input and interrupted imports.
- [ ] Keep release status at beta until the outstanding v28 feature comparison and user-visible defects are resolved. Separate signing and installer publication from local test builds.
