[SpringKit](../README.md) / Presets

# Reuse project settings

[Install SpringKit](installation.md) v0.4.0 or later. A preset is a local JSON file. SpringKit only loads one when you name it.

## Save from Review

1. Run `springkit init`, select dependencies and open Review.
2. Press **S** or click **S Preset**. Enter a name like `my-backend`. Clear any settings you want Initializr to choose next time.
3. Press **P** to preview the JSON. Press **Y** to save or **Esc** to go back. Saving returns to Review without creating a project.

![SpringKit preset editor with Kotlin, Java 21, two dependencies and optional PostgreSQL and Redis ports](screenshots/preset.png)

Use **↑ / ↓** or the mouse wheel to move. Click a row or press **Enter** to edit it. Use **← / →** to move the cursor, **Ctrl+U** to clear the field, **Enter** to apply it and **Esc** to cancel. Footer actions also respond to clicks.

The editor omits blank fields. It leaves the package blank when it follows the group and artifact automatically. Each new project gets its own artifact, name, description, project version and destination. Docker settings are separate from the Initializr request.

## Create or edit offline

```sh
springkit preset save my-backend
springkit preset list
springkit preset show my-backend
springkit preset edit my-backend
```

To use flags instead of the editor, preview the settings first. Repeat with `--apply` to write them.

```sh
springkit preset save api --build gradle-kotlin --language kotlin --java 21 \
  --group dev.example --dependencies web,data-jpa --docker postgres:15432,redis
springkit preset save api --build gradle-kotlin --language kotlin --java 21 \
  --group dev.example --dependencies web,data-jpa --docker postgres:15432,redis --apply
springkit preset edit api --dependencies web,validation
```

An edit changes only the supplied fields. A supplied list replaces the whole list. Use the editor to remove a field. Build choices are `maven`, `gradle` and `gradle-kotlin`. Language choices are `java`, `kotlin` and `groovy`. Use `--boot` for an exact Spring Boot version and `--package` to pin the package name.

## Load a preset

```sh
springkit init --preset api
springkit doctor --preset api
springkit docker --preset api
```

The first command opens an editable draft. SpringKit checks current Initializr options and dependency IDs. If a pinned version or ID disappears, use `springkit preset edit api` to clear or change it. The normal compatibility checks still apply.

[Doctor](doctor.md) checks the requested host ports. The [Docker command](docker.md) previews Compose in the current directory. Append `--apply` there to create the file. No containers start automatically.

## Share with a team

```sh
springkit preset export api team.json --apply
springkit preset import shared-api team.json
springkit preset import shared-api team.json --apply
```

Inspect the JSON before sharing it. Settings may include internal group or package names. Import accepts only known settings in a regular JSON file up to 64 KiB. Save, import and export refuse to overwrite an existing target. Only edit replaces a saved preset.

Presets live under `$XDG_CONFIG_HOME/springkit/presets` when that variable is an absolute path, otherwise under `~/.config/springkit/presets`. Names start with a letter or digit and can also contain dots, hyphens and underscores.

## Team templates

Since v0.4.8, a team can commit a reviewed preset JSON file to `.springkit/templates/api.json` and use it directly. From the repository root, create the file manually or export a personal preset with `springkit preset export my-backend .springkit/templates/api.json --apply` after creating the directory.

```json
{
  "build": "gradle-kotlin",
  "language": "kotlin",
  "dependencies": ["web", "data-jpa"],
  "docker": ["redis"]
}
```

```sh
springkit template list
springkit template show api
springkit init --template api --name order-api --dry-run
springkit init --template api --name order-api
cd order-api
springkit docker --template ../.springkit/templates/api.json
```

A name resolves only in the current directory's `.springkit/templates`. For any other location pass a path such as `./team.json`. Show validates the shared file offline. Templates use the same 64 KiB JSON schema as presets. SpringKit rejects unknown fields and symbolic link files. Keep secrets out of shared files.

Templates are opt-in. They do not install a personal preset or run scripts. Use one of `--template`, `--preset` or `--from`. Explicit settings override the template, including replacement of the full dependency list. Docker remains a separate preview until you add `--apply`.
