# WTE · Window Theme Engine

**[Download WTE 0.11.0 for Windows x64 (.exe)](https://github.com/gpioloco/Window-Theme-Engine/releases/download/v0.11.0/WTE-0.11.0-windows-x64-setup.exe)**

WTE is a Rust desktop app for Windows 11. Apply one palette across your wallpaper, Windows appearance, mouse pointers, VS Code, Neovim, Windows Terminal, GlazeWM borders, and Rillshift borders and bar accent. Export a matching Oh My Posh prompt and themes for Chrome and Firefox. Clogger can follow the same palette and appearance mode. Start from one of three bundled presets or let WTE pick an accent and build a theme from a photograph. VS Code and Neovim share ExoVoid syntax colors in both modes, with darker ink for light backgrounds.

[Install WTE](#install-wte) · [Build from source](#build-from-source) · [Apply a preset](#apply-a-preset) · [Restore previous settings](#restore-previous-settings) · [Create a custom theme](#create-a-custom-theme) · [Library components](#manage-components-across-the-library) · [Nerd Fonts](#nerd-fonts) · [Browser setup](#load-a-browser-theme) · [Screenshots](#screenshot-gallery)

![WTE’s theme library with the Canopy forest wallpaper selected and the Sienna and Blue Hour presets beside it](docs/screenshots/theme-library.png)

## Install WTE

Run `WTE-0.11.0-windows-x64-setup.exe`, then open **Window Theme Engine** from Start. Setup installs for your account in `%LOCALAPPDATA%\Programs\WTE`. To upgrade, close WTE and run the new installer. To uninstall, use **Settings → Apps → Installed apps → Window Theme Engine**. Your saved themes, pictures and restore points stay in `%LOCALAPPDATA%\WTE`. If you also want to undo applied themes, use **Library → Restore** before uninstalling.

For portable use, build the Windows executable with Cargo and run `wte.exe` directly.

WTE opens in **Library**. Select a card to preview its wallpaper and use its palette throughout the app. The **App · Light** or **App · Dark** button switches the window appearance independently of the selected theme. WTE remembers both choices. The editor follows draft palette changes as you make them. Each integration is optional. The apply results identify any enabled integration WTE could not find.

## Build from source

### On Windows

1. Install Microsoft’s C++ Build Tools. In Visual Studio Installer, select **Desktop development with C++** and include the MSVC x64 build tools and a Windows SDK. [Microsoft installation guide](https://learn.microsoft.com/en-us/cpp/build/vscpp-step-0-installation?view=msvc-170)
2. Install stable Rust using the **x64** Windows installer and choose the default MSVC toolchain. [Rust installer](https://rust-lang.org/tools/install/)
3. Open a new PowerShell window in the source directory containing `Cargo.toml`. Build and launch the release executable with the following commands.

```powershell
cargo build --release --locked
.\target\release\wte.exe
```

### Build the Windows installer

Install NSIS 3 on the build machine. On Windows the packager checks the standard NSIS installation directory and `PATH`. From the repository root, run the following command. [NSIS download](https://nsis.sourceforge.io/Download)

```sh
cargo installer
```

Cargo builds the x64 Windows release and packages it as `target/dist/WTE-0.11.0-windows-x64-setup.exe`. A custom `CARGO_TARGET_DIR` moves the `dist` folder there. The installer contains the application, fonts, wallpapers and license notices. It runs offline with standard user permissions.

### From Linux for Windows x64

Install the MinGW-w64 x86-64 toolchain and make its `x86_64-w64-mingw32-gcc`, `x86_64-w64-mingw32-windres` and `x86_64-w64-mingw32-ar` commands available on `PATH`. From the repository root, run the following commands.

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --locked --target x86_64-pc-windows-gnu
```

Copy `target/x86_64-pc-windows-gnu/release/wte.exe` to the Windows machine. The executable includes the preset wallpapers and fonts. To build the setup executable on Linux, also install NSIS 3 with `makensis` on `PATH` and run `cargo installer`.

### Run the tests

Run `cargo test --locked` from the repository root. With `nvim` on `PATH`, `cargo test --locked -- --include-ignored` also checks startup and focus-triggered colorscheme changes in a temporary Neovim profile.

## Apply a preset

| Preset | Wallpaper | Palette |
| --- | --- | --- |
| Canopy | Mist over a pine forest in Falcade, Italy | Pine, sage and warm ivory |
| Sienna | A red dune in Deadvlei, Namibia | Clay, copper and sand |
| Blue Hour | The Dolomites above St. Magdalena at dusk | Midnight blue, periwinkle and ice |

1. In **Library**, select a theme in the list. Switch between **Wallpaper** and **Editor** in the preview to see the photograph and a code sample in the selected palette.
2. Select **Apply theme**. WTE asks Windows to select the new desktop theme and checks the active theme. If Windows still needs a selection, **Apply results** gives the exact name to choose in Personalization.
3. Read **Apply results** for each enabled component. Restart open Neovim sessions after the first application. If GlazeWM reports that it saved the colors and requests a reload, use your GlazeWM reload binding or restart it.

## Create a custom theme

1. In **Library**, choose **Theme from wallpaper…** and pick a local JPEG or PNG up to 40 megapixels. The native Windows file picker accepts a selection or **Cancel**. WTE reads the image in the background and opens an editable draft named after the file. It samples visible pixels locally, groups similar hues, and selects a prominent accent and a supporting color. Grayscale photos produce neutral palettes. WTE adjusts the extracted colors for contrast against the selected surfaces.
2. To start from a preset instead, select its card and choose **New theme**. In the editor, **Choose local image…** replaces the wallpaper. **Use wallpaper colors** regenerates the six swatches from the selected image, including bundled wallpapers. You can tweak each swatch and rename the draft before saving.
3. In **Color palette → Theme mode**, choose **Light** or **Dark** for this theme. Switching back restores the swatches you edited in that mode. **Use wallpaper colors** rebuilds both palettes from the photo. Dark themes use deeper accent and secondary swatches. WTE updates these two swatches in older dark palettes on upgrade. You can still edit their colors by hand.
4. Adjust **Blur**, **Raindrops** and **Film grain** while watching the preview. The *Alpine Rain* example uses the Blue Hour photograph with blur at **8%**, raindrops at **74%** and film grain at **6%**. These three effects render into a still wallpaper.
5. **Accent** supplies the Windows accent and Rillshift’s bar accent. It also supplies the focused border for GlazeWM and Rillshift. **Surface** supplies the unfocused border. Clear **Use palette** beside either border to choose its color independently.
6. Under **Components**, select the applications to update. Leave the editor theme fields blank for ExoVoid syntax with wallpaper-based backgrounds, highlights and borders. Enter an installed VS Code theme or Neovim colorscheme name to use that editor's own theme.

![Alpine Rain in the theme editor with WTE in dark mode, a light code preview, wallpaper effects and component settings](docs/screenshots/theme-editor.png)

Choose **Save theme** to copy the imported wallpaper to the local library and return to the collection. In the library, select **Custom** to find it again. The **Editor** preview shows how the colors read together. Select **Apply theme** when you want to update your setup.

![The saved Alpine Rain theme in the Custom collection, with a code sample over the filtered wallpaper and the Apply theme button](docs/screenshots/saved-theme.png)

## Manage components across the library

Open **Components**, find **Clogger**, choose **On**, then **Apply to all themes**. This saves the switch on every preset and custom theme and sets the default for future themes. Each theme supplies its own colors. **Off** disables a component across the library. **Keep** preserves individual choices. Switches in the theme editor still let you make exceptions. To update the running applications, select a theme in **Library** and choose **Apply theme**.

![Library components showing which themes have Clogger enabled and a change staged for the whole library](docs/screenshots/library-components.png)

To remove a theme, select it in **Library**, choose **Delete theme…** beneath the preview and confirm the deletion. Deleting a custom theme removes its library entry. Wallpaper files, the current desktop and your restore point are kept. Deleted presets can be brought back with **Restore bundled presets** in the library.

## What WTE changes

| Component | Interface and scope |
| --- | --- |
| Windows desktop | WTE installs a local `.theme` in the current user’s Windows Themes folder and opens it through the registered shell handler. It checks whether Windows activated it. If selection is pending, WTE applies the wallpaper directly with `IDesktopWallpaper`. Windows controls confirmation for the full accent and appearance change. [Windows wallpaper API](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-idesktopwallpaper-setwallpaper) · [Microsoft theme file format](https://learn.microsoft.com/en-us/windows/win32/controls/themesfileformat-overview) |
| VS Code | WTE edits the default stable profile at `%APPDATA%\Code\User\settings.json`. Dark themes use **ExoVoid Classic Syntax - Dark Soft Blue**. Light themes use **WTE ExoVoid Light**, which keeps the same TextMate scopes, semantic token rules and font styles, and darkens the foreground colors. WTE scopes the palette overrides to the selected base. WTE preserves comments, unrelated settings and other theme scopes. Named profiles, workspace settings and automatic theme selection can take precedence. [VS Code theme settings](https://code.visualstudio.com/docs/configure/themes) |
| Neovim | WTE asks the installed Neovim for its config and data directories. If the executable is missing, it looks for an existing profile in Local and Roaming AppData, including `NVIM_APPNAME` and XDG overrides. It writes the colorscheme and its loader under `stdpath('data')/site/pack/wte/start/wte` and adds `after/plugin/wte-theme-engine.lua` under `stdpath('config')` for plugin managers such as lazy.nvim. Classic highlights, Tree-sitter captures and LSP token groups use colors from the same ExoVoid theme. After the initial restart, changes load on startup or when the frontend delivers `FocusGained`. [Neovim packages](https://neovim.io/doc/user/pack/) |
| GlazeWM v3 | WTE edits the colors of the focused and unfocused borders in `%USERPROFILE%\.glzr\glazewm\config.yaml` or the absolute path in `GLAZEWM_CONFIG_PATH`. The existing border enablement, tile gaps and window rules are preserved. When colors change, WTE requests a reload and redraw through the GlazeWM CLI. Border effects require Windows 11. [GlazeWM configuration](https://github.com/glzr-io/glazewm#config-window-effects) |
| Rillshift | Updates the focused and inactive border colors and the built-in bar’s accent in the active YAML profile. WTE uses `rillshift-cli.exe` to identify the running manager and reload its profile. When Rillshift is closed, WTE checks `RILLSHIFT_CONFIG_PATH`, then `PROJECTWM_CONFIG_PATH`, then `%USERPROFILE%\.rillshift\config.yaml`. Start Rillshift once to create or migrate its default profile. |
| Clogger | WTE updates the 11 color roles in both palettes and selects the theme’s light or dark mode in the existing `%APPDATA%\clogger\settings.json`. Start Clogger once to create this file. Filters, color rules, scrolling and detail preferences are preserved. Clogger reloads the file while running. A custom `--settings` path is outside this integration. [Clogger settings](https://github.com/gpioloco/clogger#colors-settings-and-rules) |
| Windows Terminal | WTE updates the named color scheme, profile defaults and explicit profile color overrides in existing Stable, Preview, Canary and unpackaged settings. It preserves JSONC comments. Presets include Terminal colors. Themes saved before 0.5 can opt in from the editor. [Windows Terminal settings paths](https://learn.microsoft.com/en-us/windows/terminal/faq#where-can-i-find-the-settings-file) |
| Oh My Posh | Exports a local prompt with a path, Git branch and command marker. Its stable filename lets the same shell profile follow subsequent WTE themes. [Oh My Posh configuration](https://ohmyposh.dev/docs/installation/customize) |
| Chrome | Updates one unpacked Manifest V3 theme with colors for the frame, toolbar, tabs, address bar and new tab page. Chrome picks up the latest palette on its next full launch. [Chrome theme format](https://developer.chrome.com/docs/extensions/develop/ui/themes) |
| Firefox | Exports a static WebExtension theme as a single XPI with colors for the frame, toolbar, tabs, address bar and new tab page. It declares the theme’s light or dark color scheme. [Firefox theme format](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/manifest.json/theme) |

### Optional mouse glow

In **Theme editor → Wallpaper effects**, turn on **Mouse glow**. Choose a color, a radius from **1–512 screen pixels**, softness and opacity from **0–100%**, and a follow delay from **0–1000 ms**. At zero softness the glow has a crisp edge. At full softness it fades from the center to the edge. Zero delay tracks the pointer immediately. Move the mouse over the wallpaper preview to try the settings, then **Save theme → Apply theme**.

The glow is off by default for presets, new themes and existing libraries. Once applied, it appears over the exposed Windows desktop and yields to application windows. A small WTE helper keeps it running after you close the editor and resumes it at sign-in. Apply a theme with **Mouse glow** off, choose **Library → Restore**, or uninstall WTE to stop the helper and remove its sign-in entry. Each theme remembers its glow settings when you switch it off.

### Frosted glass pointers

In **Theme editor → Components**, enable **Windows wallpaper, accent and mode** and **Frosted glass pointers**. Choose **Use wallpaper colors** to pick up a new photograph’s accent, or edit **Accent** yourself. The four-pointer preview updates as you edit. Save the theme and choose **Apply theme**. Presets and new themes include the pointers. In a theme saved before 0.8, turn on **Frosted glass pointers** to use the new set.

The set covers 17 Windows roles. Each file contains 32, 48, 64, 96 and 128 px artwork with its own click point. The tinted center lets the background show through, and light and dark edges define the silhouette. Busy and working pointers use a static hourglass. Apps and games that draw their own pointers control their appearance.

WTE stores each accent’s 17 files under `%LOCALAPPDATA%\WTE\cursors\glass-v1-<hex>`. It asks Windows to reload the system pointers on every apply, including when the same theme is already selected. If Personalization selects a theme but leaves stale assignments, WTE repairs the current user’s pointer roles in `HKCU\Control Panel\Cursors` when Windows allows theme-driven pointer changes. Apply results reports restrictions or reload failures. **Library → Restore** reapplies the saved pointer assignments and refreshes them before removing WTE’s cursor files. [Windows cursor reload API](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow)

![All 17 frosted glass pointers in Sienna on a light surface and Blue Hour on a dark surface](docs/screenshots/frosted-pointers.png)

### Clogger colors

The log stream, selection, controls and log severity text follow the theme. WTE uses the matching light and dark palettes saved in the theme. **Restore** recovers Clogger’s original settings file.

| Sienna · Dark | Alpine Rain · Light |
| --- | --- |
| [![Clogger with Sienna’s brown surfaces and copper accents](docs/screenshots/clogger-sienna.png)](docs/screenshots/clogger-sienna.png) | [![Clogger’s log stream with the Alpine Rain light palette](docs/screenshots/clogger-alpine-rain.png)](docs/screenshots/clogger-alpine-rain.png) |

### Rillshift colors

Presets include Rillshift. For a previously saved theme, open **Edit theme → Components**, enable **Rillshift borders and bar accent**, then save and apply. Use **Focused** and **Unfocused** to override the two border colors. The bar’s active indicator always uses **Accent**. Rillshift’s existing border enablement, frame thickness, material, and bar provider determine which colors are visible. If the manager is paused, resume it and reload the profile. **Library → Restore** restores the original file and reloads the running manager when it uses that profile.

The Sienna example below shows the Rillshift bar’s active Notepad indicator and the focused window’s top border. Captured with Rillshift 0.5.0 under Wine.

![Rillshift bar with a copper Notepad indicator and a matching border above the Notepad menu](docs/screenshots/rillshift-sienna.png)

### First use with VS Code

On **Apply theme**, WTE checks for the selected ExoVoid base. If needed, it passes the bundled upstream 1.4.0 VSIX for dark mode, or a locally generated WTE ExoVoid Light VSIX for light mode, to VS Code’s extension manager. Both packages are declarative and work offline. If WTE cannot find the CLI, **Apply results** shows the local file to select with **Extensions: Install from VSIX…**. Organization extension policies apply. A named editor override skips this installation step.

## Nerd Fonts

Open the **Nerd Fonts** tab to browse all 72 families listed by the official catalog for v3.5.1. Search by patched name or original name and preview the actual letterforms and prompt icons offline. The tab includes a link to the live catalog and each family’s full ZIP for additional variants. [Nerd Fonts downloads](https://www.nerdfonts.com/font-downloads)

1. Choose a family and select where to use it. Leave all targets unchecked to install the font for your account only.
2. Choose **Download and apply**. WTE fetches the selected family’s compressed archive from the pinned release over HTTPS and verifies its published SHA-256 checksum. It installs one variant, preferring mono, with the styles shown in the preview. Fonts register only for your account. Symbols installs as an icon fallback. Proportional fonts offer Windows and VS Code editor targets. WTE reuses installed families and verified downloads. Font choices are independent of wallpaper and theme switches. [Nerd Fonts v3.5.1](https://github.com/ryanoasis/nerd-fonts/releases/tag/v3.5.1)
3. Open a new terminal tab or reload your editor. **Library → Restore** restores previous settings and removes font files and registrations WTE added. Fonts you already had and the verified download cache stay available.

| Target | Where the font appears |
| --- | --- |
| Classic Windows text | Opt in to change captions, menus, status bars and dialogs that use Windows system text settings. Start, Settings and apps that draw their own text choose their own fonts. [Windows typography](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography) |
| Windows Terminal | Sets the default font face and updates profile-specific face overrides. Neovim, lazygit and shell prompts in those profiles inherit the font. Font sizes and weights are preserved. [Terminal font settings](https://learn.microsoft.com/en-us/windows/terminal/customize-settings/profile-appearance#font-face) |
| VS Code | Sets the editor and integrated terminal fonts in the default Stable user profile. Workspace and named-profile overrides still take precedence. [VS Code terminal fonts](https://code.visualstudio.com/docs/terminal/appearance#_text-style) |
| Graphical Neovim | Sets `guifont` through a separate startup file in the detected Neovim profile and carries over existing size options. Restart a client that honors `guifont`, such as Neovide. For terminal Neovim, select its host above. [Neovim font options](https://neovim.io/doc/user/options/#%27guifont%27) |

| Official catalog in dark mode | Search by original name in light mode |
| --- | --- |
| [![Nerd Fonts catalog with 0xProto selected](docs/screenshots/nerd-fonts.png)](docs/screenshots/nerd-fonts.png) | [![Searching for Atkinson Hyperlegible shows its patched family and application settings](docs/screenshots/nerd-font-search.png)](docs/screenshots/nerd-font-search.png) |

## Fit a tiled Windows Terminal

If Neovim and lazygit both leave a strip inside the right window border, choose **Edit theme → Components → Fit terminal to tiled windows**, then **Save theme → Apply theme**. Open a fresh Terminal window with the affected profile. This option removes Terminal padding, hides the scrollbar and turns off character-grid snapping. It also updates padding and scrollbar overrides on individual profiles and fills missing default font metrics from the startup profile. This covers a known difference between the profile used to size a new window and the defaults used by directly launched console programs. [Terminal startup sizing discussion](https://github.com/microsoft/terminal/issues/18872)

**Windows Terminal colors** can be switched independently. **Library → Restore** recovers the previous settings. [Terminal profile appearance](https://learn.microsoft.com/en-us/windows/terminal/customize-settings/profile-appearance) · [Terminal resize settings](https://learn.microsoft.com/en-us/windows/terminal/customize-settings/interaction#snap-window-resizing-to-character-grid)

To narrow down a remaining strip, compare a new floating Terminal window with the same profile tiled in GlazeWM. In PowerShell, `[Console]::WindowWidth` reports the number of columns available to an application. A difference between the two windows helps distinguish a tiling issue from a Terminal profile setting.

## Use the Oh My Posh prompt

Enable **Oh My Posh prompt** in the theme editor, save and apply. **Apply results → Copy path** gives the generated configuration. To connect an existing PowerShell setup once, wrap the Oh My Posh initialization in your PowerShell profile as shown below. Put your current initialization line in the `else` branch so Restore brings your usual prompt back. If your current line uses a named theme or a custom path, keep those arguments in that branch.

```powershell
$wtePrompt = Join-Path $env:LOCALAPPDATA 'WTE\prompt\wte.omp.json'
if (Test-Path -LiteralPath $wtePrompt) {
    oh-my-posh init pwsh --config $wtePrompt | Invoke-Expression
} else {
    oh-my-posh init pwsh | Invoke-Expression
}
```

![Canopy prompt preview rendered by Oh My Posh, showing the project path and Git branch](docs/screenshots/oh-my-posh.png)

Open a new shell after applying a theme. WTE writes the local prompt file. Your shell profile controls initialization. Other supported shells can use the same file with their usual `--config` option. [Oh My Posh shell setup](https://ohmyposh.dev/docs/installation/customize)

## Load a browser theme

To add a browser to a preset, choose **Edit theme** to make a custom copy. In the editor, enable **Chrome**, **Firefox**, or both under **Components**. Choose **Save theme**, then **Apply theme** in the library. **Apply results → Copy path** gives you the exact folder or file for each browser. Browser components start turned off, including when opening older libraries.

**Chrome with the full WTE palette**

1. Apply a WTE theme with **Chrome** enabled. In `chrome://extensions`, enable **Developer mode** if your organization permits it. Select **Load unpacked** and open `%LOCALAPPDATA%\WTE\browsers\chrome`. Do this once per Chrome profile, including when upgrading from an older WTE theme-specific folder. [Chrome’s local installation guide](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world#load-unpacked)
2. Apply another WTE theme with **Chrome** enabled. WTE replaces the palette in the same folder. Chrome keeps displaying the current palette until its next full launch. Use Chrome’s menu → **Exit**, then reopen it. If WTE reports a locked cache, exit Chrome and apply the theme again before reopening. [Chromium’s theme loading implementation](https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/themes/theme_service.cc)

**Chrome with live Windows colors**

For changes while Chrome is open, use Chrome’s default theme. In **Settings → Appearance**, enable **Follow device colors** and select **Device** for light/dark mode. Enable **Windows wallpaper, accent and mode** in WTE for each theme you switch between. Chrome builds its own palette from the Windows accent when Windows activates the theme. This option works with the **Chrome** export checkbox off. [Chromium’s Windows appearance setting](https://chromium.googlesource.com/chromium/src.git/+/e13dfc49bce115b470413f4a5814353eb7f2942a) · [Chrome appearance modes](https://support.google.com/chrome/answer/9275525?hl=en)

**Firefox**

Open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on** and select **firefox.xpi**. Check **Add-ons and themes → Themes** for the enabled theme. A temporary theme lasts until Firefox restarts. Lasting installation in standard Firefox requires a Mozilla-signed package. [Firefox temporary installation](https://extensionworkshop.com/documentation/develop/temporary-installation-in-firefox/) · [Mozilla signing and distribution](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/)

Firefox exports remain in `%LOCALAPPDATA%\WTE\browsers\wte-<theme-id>\firefox.xpi`. Reload the exported file in Firefox after changing its palette. Both browser exports contain a color manifest and request no permissions.

## Restore previous settings

Choose **Library → Restore → Restore settings**. WTE remembers each component immediately before its first change and keeps that restore point across theme switches and app restarts. After a successful restore, the next apply starts a new restore point. Your WTE theme library and imported pictures stay available.

| Component | What to expect after Restore |
| --- | --- |
| Windows desktop | WTE opens a saved copy of your previous desktop theme, through Windows Personalization. It restores the wallpaper, accent, appearance mode and saved mouse pointer assignments, and reapplies separately assigned monitor wallpapers. |
| Windows Terminal, VS Code and GlazeWM | WTE restores the original config files byte for byte and removes a settings file it created. It asks VS Code to uninstall any theme extension it installed. Reload the editor window. WTE requests a GlazeWM reload when the CLI is available. |
| Rillshift | WTE restores each edited profile from its original bytes. It reloads the active profile when Rillshift is running and unpaused. |
| Neovim | WTE restores existing files and removes the package files and startup hook it added. Restart Neovim. To check the detected profile, compare the paths in **Apply results** with `:echo stdpath('config')` and `:echo stdpath('data')`. |
| Oh My Posh | WTE restores the prior contents of the exported prompt file, or removes it if WTE created it. With the conditional setup above, the next shell uses your previous initialization. |
| Chrome and Firefox | WTE restores the exported files. If you activated a theme in the browser, reselect your previous theme in Chrome’s **Appearance** settings or Firefox’s **Add-ons and themes**. |

WTE stores its restore point under `%LOCALAPPDATA%\WTE`. If you edited a file after applying a theme, Restore saves its current contents under `backups\restore-<id>\` before replacing it. **Restore results** lists the backup location and any component that needs another attempt. You can run Restore again after resolving an error.

Full restore points begin with version 0.4. WTE can also recover the earliest available VS Code backup from an older release and a GlazeWM backup when its other settings match the current profile. Earlier releases did not capture the original desktop or Neovim state.

WTE runs with the current user’s privileges. Theme switching works offline without a service, scheduled task, startup entry or editor extension downloads. The optional pointer repair writes only the current user’s mouse scheme name and role paths. The separate Nerd Fonts installer uses Windows’ HTTPS client and the current user’s standard Fonts registration under `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts`. Setup registers WTE in the current user’s Installed apps list. Local builds of the app and installer are unsigned. An organization’s application-control policy may require an approved or signed build. The repository includes the Rust source, dependency lockfile and Windows privilege manifest for review.

## Credits

ExoVoid is by GinoPioLoco and uses the MIT license. WTE bundles the published 1.4.0 extension. Its Dark Soft Blue JSON matches the pinned source. [Theme source](https://github.com/gpioloco/ExoVoid/blob/58413770f8575c8835073f6d769c9951f46bbe55/themes/ExoVoidClassicSyntax_DarkSoftBlue.json) · [Extension listing](https://marketplace.visualstudio.com/items?itemName=GinoPioLoco.exovoid) · [ExoVoid license](assets/exovoid/LICENSE)

The header’s stacked wallpaper sheets use Lucas Markes’s Hairline approach to isometric linework and hover motion, drawn directly in egui. [Hairline](https://github.com/lucasmarkes/hairline)

The bundled photographs use the Unsplash License. The UI uses DM Sans under the SIL Open Font License. [Wallpaper credits](assets/wallpapers/CREDITS.md) · [Unsplash License](https://unsplash.com/license) · [DM Sans license](assets/fonts/OFL.txt)

## Screenshot gallery

The WTE screenshots show the Windows build running under Wine. The component screenshots show the generated themes loaded in isolated Linux application profiles. Select a thumbnail to open it at full size.

| Theme library | Apply a component to all themes |
| --- | --- |
| [![Canopy selected in the theme library with its wallpaper and palette visible](docs/screenshots/theme-library.png)](docs/screenshots/theme-library.png) | [![The Components tab with Clogger set to On for all themes](docs/screenshots/library-components.png)](docs/screenshots/library-components.png) |

| Clogger · Sienna, dark | Clogger · Alpine Rain, light |
| --- | --- |
| [![Clogger’s message stream with Sienna’s dark brown surfaces](docs/screenshots/clogger-sienna.png)](docs/screenshots/clogger-sienna.png) | [![Clogger’s message stream with Alpine Rain’s light blue surfaces](docs/screenshots/clogger-alpine-rain.png)](docs/screenshots/clogger-alpine-rain.png) |

| Sienna preset | Blue Hour preset |
| --- | --- |
| [![Sienna with its copper and sand swatches and red dune wallpaper](docs/screenshots/preset-sienna.png)](docs/screenshots/preset-sienna.png) | [![Blue Hour with its mountain wallpaper and blue and periwinkle swatches](docs/screenshots/preset-blue-hour.png)](docs/screenshots/preset-blue-hour.png) |

| VS Code · Alpine Rain, light | Neovim · Sienna Dusk, dark |
| --- | --- |
| [![Rust in VS Code with pale Alpine Rain surfaces and darker ExoVoid syntax](docs/screenshots/vscode-light.png)](docs/screenshots/vscode-light.png) | [![Rust in Neovim with Sienna’s dark brown background and original ExoVoid syntax](docs/screenshots/neovim-dark.png)](docs/screenshots/neovim-dark.png) |

| Google Chrome for Testing · Sienna Dusk | Firefox · Alpine Rain |
| --- | --- |
| [![Chrome Appearance settings with WTE Sienna Dusk active and a copper and brown toolbar](docs/screenshots/chrome-dark.png)](docs/screenshots/chrome-dark.png) | [![Firefox’s Themes screen with WTE Alpine Rain enabled and a pale blue-gray toolbar](docs/screenshots/firefox-light.png)](docs/screenshots/firefox-light.png) |

The Alpine Rain desktop theme points Windows to this rendered wallpaper, shown here at reduced resolution.

![Blue Hour mountain wallpaper after applying blur, raindrops and film grain](docs/screenshots/alpine-rain-wallpaper.jpg)
