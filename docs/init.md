[SpringKit](../README.md) / Project generation

# Create your first project

Open an interactive terminal with internet access. The current directory is the default parent folder. Press **P** in Project or Review to change it.

```sh
mkdir -p "$HOME/projects"
cd "$HOME/projects"
springkit init
```

This walkthrough creates a Kotlin service called `order-api` with Gradle Kotlin DSL, Spring Web and Spring Data JPA. The examples show a 96 × 26 terminal. Available versions, defaults and advisories change over time.

## Load settings in the TUI

In the development build, open `springkit init` and choose a footer action from Project, Dependencies or Review. You can also press **↓** past the last Project field, then **← / →** and **Enter**.

- **I Import project** opens a folder browser. Open a module with one Maven or Gradle build file and select **Preview this project**. See [what gets copied](#reuse-a-local-project).
- **T Team templates** lists [named templates](presets.md#team-templates) from `.springkit/templates` under the displayed folder. Navigate to a different repository root to see its templates.

Use **← / →** or **Tab** to switch tabs, **↑ / ↓** or the wheel to move, and **Enter** or a click to open a row. Choose `../` to go up. **Esc** backs out of a preview or closes the browser without applying changes.

Check the preview, including any skipped dependencies. Press **Enter** or click **Apply** to update the draft. Project imports replace dependency selections. Templates replace them when they specify a nonempty list. Other fields keep their current values unless supplied by the source. Check the package before generating. The name, artifact and destination stay yours. SpringKit rechecks compatibility and leaves the source untouched. Docker services remain optional.

### 1. Configure the project

![SpringKit starts with the Build field highlighted in Project and the dependency catalog on the right.](screenshots/project.svg)

Use **↑ / ↓** to move between fields. Press **Enter** to open a list, move with the arrow keys and press **Enter** to apply. In a text field, press **Enter**, **Ctrl+U** to clear the old value, then type and press **Enter** again. **Esc** discards an edit.

| Field | Choose or enter |
| --- | --- |
| Build | Gradle - Kotlin |
| Language | Kotlin |
| Group | `dev.example` |
| Artifact | `order-api` |

Build and language are independent. For a Java project with Maven, select **Maven** and **Java** instead. Name follows Artifact and Package becomes `dev.example.orderapi`. Edit either to override it. Press **Enter** to confirm a valid Package and move to Dependencies, even if you kept the default. Press **R** on that field to restore automatic updates.

At 88 columns or more, both panes are visible. Use **Tab** or **Shift+Tab** at any width to switch panes. The minimum size is 40 × 12.

#### Arrow keys and mouse (v0.3.0 and later)

In v0.2.0, **← / →** cycle through field values. In v0.3.0 and later, they move between Project and Dependencies. From Dependencies, **→** opens Review and **←** goes back from Review. In a text field, **← / →** move the cursor.

In terminals with mouse reporting, click a field to edit it, a choice to apply it, or a dependency row to toggle it. Click the destination to change folders. The wheel moves through the pane under the pointer. You can also click the action labels at the bottom.

#### Choose where to save

Press **P** in either pane or in Review. Type an existing parent folder or press **Tab** to open the macOS folder picker or a Linux desktop dialog (Zenity or KDialog). If a dialog is unavailable, enter the path directly. Relative paths start in the directory where you launched SpringKit. You can also use an absolute path or `~/projects`. Enter spaces without shell quotes.

```text
Parent folder
~/projects▏

Project destination
~/projects/order-api

Tab Browse   Enter Apply   Esc Cancel
```

Choosing a folder fills the input. Check the preview and press **Enter** to apply it or **Esc** to keep the previous location. **Ctrl+U** clears the field to use the current directory. SpringKit appends the Artifact name automatically. The parent path stays local. If the destination already exists, change the parent or Artifact before generating.

### 2. Select dependencies

Press **/** and type `spring web`. Press **Enter** to focus the results, then **Space** on Spring Web. Repeat with `spring data jpa`. Search matches names, IDs and categories locally. In v0.3.0 and later, **↑** on the first result returns to the search field and **↓** returns to the results.

![Spring Data JPA is checked. The header shows two selections even though the filter only shows one result.](screenshots/dependencies.svg)

The header shows **2 selected** because Spring Web stays selected across searches. Press **Space** again to remove a selection or **Esc** to clear the filter. You can also continue with no dependencies.

### 3. Review the request

Click **Review** or press **Ctrl+R** from either pane, including while searching or editing. This applies the current edit, highlighted choice or valid folder. You can also press **Enter** or **→** in the dependency list.

Review the fields, dependency IDs and destination. Scroll with **↑ / ↓**. Press **Esc** to go back. Click **Generate** or press **Enter** or **G** to request the archive and start the checks. If Generate is disabled, check the message above the footer.

![Review lists the destination ./order-api, Kotlin, Gradle Kotlin DSL and the selected data-jpa and web IDs.](screenshots/review.svg)

In v0.4.0 and later, press **S** or click **S Preset** to [save reusable settings](presets.md) and return to Review. This does not generate a project.

### 4. Decide whether to save

SpringKit checks the staged project's dependency metadata before creating the destination. An advisory can come from a build plugin. A partial graph means some transitive versions remain unverified.

![Dependency warnings show a Commons Lang advisory, incomplete coverage and the default No decision.](screenshots/consent.svg)

**The default is No.** Scroll through the report. If you are unsure, press **N** or **Esc** to discard the staged copy and return to review. Press **Esc** again to change settings. Press **Y** to accept the displayed risks and save this project. In v0.3.0 and later, clicking **Y Save anyway** also accepts them. **Enter** never accepts a warning.

On success the terminal returns to your shell and prints the created path.

```text
Created ./order-api
```

With the example above, run `cd "$HOME/projects/order-api"` to inspect `build.gradle.kts`, `gradlew` and `src/main/kotlin/dev/example/orderapi/`. The `init` command never runs the wrapper, installs project dependencies or launches the application.

## Release and advisory checks

- Java choices are limited to [Oracle-designated LTS releases](https://www.oracle.com/java/technologies/java-se-support-roadmap.html) offered by Initializr. The current list is 8, 11, 17, 21 and 25. SpringKit keeps an eligible default, otherwise it prefers the highest offered LTS release. An absent default requires an explicit choice. With no recognized Java LTS option, generation is blocked.
- At startup SpringKit fetches the public [endoflife.date catalog](https://endoflife.date/docs/api/v1/). When it identifies a maintained LTS line among the offered Spring Boot releases, choices are restricted to that line or other eligible LTS lines. A stable release or [extended commercial support](https://spring.io/support-policy/) alone does not establish LTS.
- Initializr controls library versions through the build and dependency management. SpringKit reads the generated Maven or Gradle declarations and uses the Boot BOM for recognized managed versions. It leaves those constraints intact. The report distinguishes LTS, end of life, no LTS designation and unknown status. When no LTS choice is exposed, you can cancel or accept an exception for this project only.
- Package coordinates and versions are sent to Maven Central, [deps.dev](https://docs.deps.dev/api/v3/) and [OSV](https://osv.dev/) for version and advisory lookup. These checks do not send project names, descriptions or source files. Results include advisory IDs and CVE aliases when available. Missing versions, service failures and partial coverage require explicit approval.
- The report covers recognized declarations and candidate transitive versions. It cannot reproduce every Maven or Gradle resolution rule without running the build. SpringKit queries up to 32 root graphs and checks up to 2,000 package versions. For missing graphs it follows explicit compile and runtime dependencies across publishers, including build plugin dependencies. The fallback starts up to 96 POM requests, with six in flight at most, and stops scheduling new batches after 20 seconds. It reports incomplete coverage when graphs are unavailable. Maven inheritance, exclusions, conflict resolution and Gradle variants can change the actual versions. An empty advisory result only covers the versions queried.

Esc cancels generation before publication. At the top level Esc asks before discarding changes. Ctrl+C exits from any screen.

## Network and output

SpringKit loads metadata at startup and checks dependencies when a Boot version is selected. Search and navigation work locally. Incompatible selections move to the top with a `[!]` marker. Remove them with Space or choose a compatible Boot version. If loading fails, press R to retry.

Confirmation sends an encoded form to Spring Initializr. A failed generation keeps the draft available for retry or editing. The archive is limited to 32 MiB, 128 MiB expanded and 4,096 entries. SpringKit checks paths, file types and the root build file in a private temporary directory. It publishes the directory without overwriting an existing file, folder or symlink.

Next: [Inspect and edit the generated build](existing-projects.md).

## Scripted generation

Since v0.4.6, `--dry-run` reads the live Initializr catalog and release metadata, checks compatibility and prints the destination and request fields. It never downloads the ZIP or writes files.

```sh
springkit init --name order-api --language kotlin --build gradle-kotlin --dependencies web,data-jpa --dry-run
springkit init --preset backend --name order-api --no-interactive
```

The second example requires a saved `backend` preset. It downloads and scans a temporary project, prints the report to stderr and exits unsuccessfully without saving. To explicitly accept the report, including potential advisories and incomplete coverage, rerun with `--no-interactive --accept-warnings`. This accepts the new scan on that run. Download, extraction and scan errors still stop generation. No build scripts run.

Use `--parent DIR` for an existing parent. The name also sets the artifact ID unless you pass `--artifact ID`. Explicit options override the preset, including replacing its entire dependency list. Omit both mode flags to edit the proposed settings in the TUI. Run `springkit init --help` for all options. Existing destinations are never replaced.

## Reuse a local project

Since v0.4.7, point `--from` at a single module with one regular `pom.xml`, `build.gradle` or `build.gradle.kts`.

```sh
springkit init --from ../order-api --name payment-api --dry-run
springkit init --from ../order-api --name payment-api --package dev.example.payment
```

SpringKit reads the build type, literal Boot parent or plugin version, group and Java version (Maven `java.version` or Gradle `JavaLanguageVersion.of`). A single `*Application.java`, `.kt` or `.groovy` under `src/main` supplies language and package. Renaming keeps the original package unless you override it. Check defaults when a setting is missing. Supply both `--language` and `--package` to skip source discovery.

SpringKit matches direct non-test coordinates locally against the requested Boot catalog. It reports unmatched entries and skips version pins, custom plugins, source files and project configuration. It never runs the build. Use `--boot` for an unavailable version and `--dependencies` to replace the inferred list. Choose one source per request. Generation sends the resulting settings to Spring Initializr.
