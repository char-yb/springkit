[SpringKit](../README.md) / Existing projects

# Inspect and edit an existing project

[Install SpringKit](installation.md) v0.2.0 or later. If you already have it, skip to [Choose the module](#choose-the-module).

## Optional source build

From the SpringKit repository root, use a stable Rust toolchain. This puts the local executable first for the current shell only.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
springkit deps --help
```

## Choose the module

Change to your Spring project directory. For a multi-module build, enter the module that owns the dependency. SpringKit reads exactly one regular file named `pom.xml`, `build.gradle` or `build.gradle.kts` in the current directory. It rejects symlinks, multiple build files and files larger than 4 MiB.

## Inspect direct dependencies

```sh
springkit inspect
```

A Gradle project might show the following output.

```text
build.gradle.kts (direct declarations only)
implementation org.springframework.boot:spring-boot-starter-data-jpa
runtimeOnly org.postgresql:postgresql
```

Inspection lists recognized scopes and coordinates. It does not resolve inheritance, transitive dependencies or version catalogs. Keep one top-level dependency block and one literal Gradle declaration per line. A partial result disables editing.

## Preview, apply and undo

In a project that already manages Spring Boot starter versions and lacks Validation, preview the change first.

```sh
springkit deps add org.springframework.boot:spring-boot-starter-validation
```

For Gradle Kotlin DSL, look for this line in the preview.

```diff
+ implementation("org.springframework.boot:spring-boot-starter-validation")
```

Apply only after reviewing the scope and checking the version is managed. Coordinate edits are offline and skip compatibility checks.

```sh
springkit deps add org.springframework.boot:spring-boot-starter-validation --apply
git diff
```

SpringKit adds one versionless Maven dependency with the default compile scope or one Gradle `implementation` entry. It will refuse a duplicate coordinate. To undo the example, preview removal and then apply it.

```sh
springkit deps remove org.springframework.boot:spring-boot-starter-validation
springkit deps remove org.springframework.boot:spring-boot-starter-validation --apply
```

Removal requires a single plain declaration. Explicit versions, test scopes and custom exclusions require manual review. Related plugins, tests and configuration files remain untouched. Run your normal build and test suite after a change.

Need the right coordinate? [Search by Initializr ID and check the Boot version](dependency-checks.md).
