# Feather

Feather helps you understand which apps are using your Windows PC and what you can leave running.

## Run

Open `Feather.exe` as a normal user. No installer, startup entry, background service, telemetry or network access. Close the window to exit. This early build is unsigned. Verify downloads against a checksum from a trusted source.

## Start on Home

1. Check processor and memory use. **Review alerts** narrows the list to activity worth checking. Some checks take a minute of live updates.
2. Choose an activity if you like. Everyday is the default. Work, Creative and Study change suggestions for this session. Gaming opens a preview. Selecting an activity alone never stops an app.
3. Select an app to see what Feather noticed and what could happen if you close it. Type an app name to search. Enter opens the first visible match. Esc goes back or clears your search.
4. **Back to list** takes you back without changing anything. **Close app** asks for confirmation before requesting that eligible windows in the selected app group close. Save your work first. Some apps may minimize or keep running in the background.

| Label | What to do |
| --- | --- |
| Keep running | Leave the app alone if you need it or are unsure. |
| Optional | Consider closing the app if you have finished using it. Feather cannot tell whether your work is saved. |
| Needs attention | Read the explanation. A busy app can be working normally. |
| Unknown | Feather has no guidance for this name. Check Advanced for the file location. |

Alerts appear first, then groups with the largest memory readings. **Advanced** opens the original table and selects the group you were reading about. Choose **Home** to return. F2 switches views.

## Closing an app

On Home or **What can I close?**, look at the button on the right of the app. In Advanced, select a row to see the button alongside the app details.

- **Close app…** appears for eligible optional groups with a detected visible window. Review the app name and path. Confirming requests that available main windows for this app group close, including multiple instances. Feather skips windows hidden by Windows and checks for disabled windows that may be waiting for input. Two seconds after sending a direct close request, it checks whether the original processes are still running. For Nox, check each device for an exit prompt or shut it down in the multi-instance manager. Save first. Choose No or Esc to cancel. Feather never converts a failed request into forced termination.
- **How to stop** gives instructions for optional features without a supported close request. For example, use the lighting or recording settings in the owning app. Switching off a feature may leave its background process running.
- **Details** shows the evidence for other apps. Check saved protections, active tasks and hardware dependencies before deciding.

Additional window-only support includes Nox, DeepSeek Harness, Snipping Tool, Windows Settings, Windows video player and selected editors, browsers and chat apps. This permission does not grant force termination or priority changes. Apps with hosted windows or tray-only interfaces may need to be closed from their own controls.

## Startup apps

Choose **Startup apps** next to search on Home. Feather reads the current user's Run entries, both machine Run registry views, and the user and shared Startup folders on demand. It never executes the listed commands. It compares the executable path with the latest process snapshot and reports matching private memory. Refresh reloads the sign-in list. Resume live updates if process monitoring is paused.

Registered entries can be disabled. A match cannot establish whether an app launched at sign-in. A shortcut, launcher or updater can start a different process. The list excludes services, scheduled tasks and some packaged apps. Use **Open Windows Startup Apps** to see Windows controls and decide what to change. Feather does not enable, disable or delete startup entries. Changing sign-in behavior does not close the app currently running.

## What can I close?

Choose **What can I close?** on Home or press F4. Press it again to return to the full list.

- **Optional** shows apps or features you may be finished with. Check for unfinished work. Some items are best managed in their own settings, such as game capture, lighting or an emulator. A visible app can still be optional.
- **Keep running** covers Windows components, services, device helpers, selected activity needs, saved protections and other groups Feather does not suggest closing. You may only need a service for a particular feature. This label advises against ending individual workers.
- **Check first** covers unresolved names and certain detached tools with no detected main window or live parent link and at least a minute of low activity. Some background work is intentionally quiet.

Select a row to check the evidence. Feather samples the foreground process, visible titled windows, Windows service registrations and system session membership. It does not save window titles. Service lookups can be incomplete under restricted permissions. Low activity means below 0.1% CPU and 16 KiB/s of I/O during consecutive samples. Activity gaps over 12 seconds reset this measurement.

Advice is based on observations, file names and the current activity. Feather cannot know whether you still need a feature or whether a document is saved. It never closes anything automatically based on these recommendations. Added catalog labels do not expand the process action list.

## Prepare for a game

1. Select **Gaming** on Home. The list is a snapshot. All apps start at **Keep**. Scroll or use Next to check other pages.
2. Choose **Lower** to give an app less CPU scheduling priority. **Select Lower for all** selects this option across all pages, replacing any pending Close choices. It does not free memory. Use **Clear** to return to Keep.
3. Choose **Close** only for apps you are finished with. Save work first. This asks all visible main windows for the group to close. Some apps will prompt, minimize or leave helpers running. Gaming Mode never force-quits. Gradle workers can only be lowered.
4. Choose **Exclude** to remember a gaming exception for this app location immediately. **Include** removes that exception. For protection throughout Feather use **Always keep** in App info & settings.
5. **Review & apply** shows the app groups, paths and counts. The default answer is No. On approval, Feather checks eligibility again and skips processes that are new, changed or inaccessible. The preview adds private memory only for apps marked Close. Actual recovery may be smaller.
6. After playing, open Gaming and select **Restore priorities**. Feather also tries this on normal exit. Only processes Feather successfully lowered from Normal and that still have Below normal priority are eligible. Closed apps are not reopened. If Feather crashes or is force-closed its in-memory restore list is lost.

Refresh list or reopen Gaming to take a new snapshot and reset pending choices. Exclusions and tracked priority changes survive a refresh. Gaming Mode does not automatically react to new apps. Run one Feather instance at a time.

Only a small list of supported apps is eligible. Known game launchers, chat clients, graphics components, protected apps and unrecognized executables are left alone. Feather checks observed launch relationships, including descendants of recognized launchers. It cannot identify every game dependency or detect a game running inside your browser. Keep anything you need, including voice, downloads and recording tools.

## Why is my PC slow?

Open **Why is my PC slow?** or press F3 on Home while the slowdown is happening. The report shows the busiest processor user, largest private working set and highest rate of data transfer. Select a row for advice. The overview highlights at least 80% total processor use or 90% physical memory use in the latest reading. These are prompts for investigation. A single reading cannot establish a cause. GPU, temperatures and physical disk latency are outside this report.

The optional-app estimate adds the private working sets of groups eligible for a close request in your current activity. This approximates how much physical memory a complete exit might release at that moment. Protected windows, background helpers, changing usage or a canceled close can reduce the result. No action is taken by the report.

## App info and saved choices

Select an app and choose **App info & settings**. Product and company names come from the file's Windows version information when available. They are self-reported, without signature verification. The executable location and live launch relationships can help you identify an app. A launch relationship alone cannot establish whether one app depends on another.

- **Always keep** blocks closing, force ending and priority changes through Feather for that app location and role. Turn it off to restore the usual controls.
- **Mute Home alerts** hides this group's warnings on Home. Advanced still shows all findings.

Feather stores only the chosen flags and hashed location identifiers in `%LOCALAPPDATA%\Feather\preferences-v1.txt` when you use these switches. Hashes are not encryption. Different install paths have separate settings. To reset all choices, close Feather and remove this preferences file. Activity choices and process history remain in memory.

## Advanced view

- Click a column heading to sort. Resource columns start with the largest values.
- Type to filter by name, category, executable path or exact PID. Backspace edits, Esc clears.
- Select a row for guidance, executable path and a preview of PID / parent ID pairs. Use the wheel, arrow keys, Home, End or Page Up/Down.
- F8 pauses or resumes sampling. F5 takes one sample even while paused. Sampling runs every five seconds and skips minimized windows.

## Manual controls in Advanced

Select a supported row and click **Actions** or press **F9**. Choose an action and review the executable path, group size and PID preview. **An action covers the entire selected group even if you searched for one PID.** Choose No (the default) or Esc to cancel.

| Action | Effect |
| --- | --- |
| Request close | Posts a close request to visible, unowned top-level windows. Look for save prompts. Background processes may continue. There is no automatic escalation. |
| Lower priority | Changes Normal priority to Below normal. This can reduce responsiveness. |
| Set priority back to Normal | Changes Below normal to Normal, including apps that started at Below normal. There is no stored priority history. |
| Force end group | Requests immediate termination of eligible processes. Unsaved data can be lost and builds interrupted. This is irreversible. |

Actions target a snapshot. New processes are excluded. A result counts processes that accepted a request. Exit may take time. Refresh with F5 to check. Paused views stay paused.

Eligible executable names include Chrome, Firefox, Brave, Edge, VS Code, Discord, ChatGPT, Spotify, VLC, Notepad++ and Steam. Gradle workers identified by their Java command line support priority changes and force termination. Check for active builds before acting. A name match does not authenticate an app.

Feather skips system-critical processes, itself, Windows-directory executables (except window-close requests for the standard Settings and Snipping Tool paths), session zero, other sessions or accounts, and targets whose path or creation time cannot be verified. It requests no elevation. Generic Java hosts and apps outside the supported list stay read-only. No alert automatically starts an action.

## Alerts

Press **F6** or click **Alerts** to show flagged groups. Select a row to read the evidence. Press **F7** or click the amber evidence line to cycle through multiple findings. Type a rule name to narrow the list. F6 returns to all groups and Esc clears your search.

| Rule | Trigger for one group |
| --- | --- |
| Gradle cluster | At least 8 recognized Gradle workers |
| Rapid growth | Count doubles and adds at least 10 processes within 30 seconds |
| High turnover | At least 6 arrivals and 6 departures observed within 30 seconds |
| Missing parents | At least 3 members and at least half of a runtime, helper or Gradle group lack a live original parent for 30 seconds |
| Helper still running | Feather saw a runtime, Gradle worker or helper with a different parent group, then observed that same child for 30 seconds after losing sight of the parent |
| Sustained CPU | At least 10% of machine capacity across consecutive intervals for 30 seconds |
| Sustained I/O | At least 25 MiB/s across consecutive intervals for 30 seconds |
| RAM growth | At least 256 MiB and 25% growth over roughly a minute with equal initial and final process counts |

An alert invites review. A game, build, update or browser session may legitimately cross these thresholds. A parent may exit by design. Feather compares creation times to avoid mistaking a newer process with a recycled PID for the original parent. A missing parent is assessed at group level and membership can change.

Trend history stays in RAM for at most 64 samples per current group. A gap over 12 seconds resets trends. Exiting clears the samples. Filtering does not stop monitoring. Processes that start and finish between scans can be missed. Turnover measures observed changes in continuously visible groups and cannot prove that an app crashed. Changes in access to a path or command line can change group membership.

## What the numbers mean

Feather groups processes by image name, available path and Gradle classification. A group may include unrelated workloads, especially for shared runtimes. Name-based labels are hints. They do not verify publisher, origin or safety. Parent IDs may refer to processes that have exited or IDs Windows has reused.

RAM is the sum of working sets. Shared pages can appear more than once, so this cannot predict how much RAM closing an app would free. CPU shows the share of machine capacity used over a sample interval. I/O counts reads and writes including device and network traffic. New processes need a second sample for rates. Pausing or minimizing extends the measurement interval. On systems with multiple processor groups, overall CPU may reflect a single group.

Feather checks Java command lines locally for the Gradle daemon class and discards the command line. Eight or more matches in a group trigger a review hint. This threshold is a heuristic. It does not establish a loop, idleness or permission to close anything. Protected processes may hide paths or command lines.

## Build and test

Target Windows 10 or 11 x64 with stable Rust (MSVC toolchain), Visual Studio C++ Build Tools and Windows SDK. From the repository root run

```powershell
cargo fmt --check
cargo test --release --locked
cargo build --release --locked
Get-FileHash .\target\release\feather.exe -Algorithm SHA256
```

The interactive integration test creates three disposable copies of the test binary with offscreen windows, changes their priority, closes one and terminates the other two. It skips when no interactive token is available.

The first build downloads the crates pinned in Cargo.lock. Windows CI builds and tests the executable and uploads it with SHA256SUMS.txt as a workflow artifact.

## Contributing

To extend the offline catalog, add one line to `knowledge/apps.tsv` in the format `lowercase.exe|Display name|Category|Plain-language advice`. The file uses vertical bars as separators and is embedded at build time. Keep executable names unique. Catalog entries provide guidance only and cannot add a new executable to the action allowlist. Run the tests before proposing a change.

Other classification rules live in `src/scan.rs` and trend checks in `src/watch.rs`. Keep guidance conservative, include a test for new heuristics and redact usernames, paths and arguments in issue reports. The scanner uses native NT process information layouts specific to Windows x64. Please include the Windows build number when reporting missing or incorrect metrics.

Version 0.8.1 has no automatic game detection or persistent process history. The custom-drawn interface has limited screen reader support.

MIT licensed. See LICENSE.
