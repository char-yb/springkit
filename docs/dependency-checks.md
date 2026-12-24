[SpringKit](../README.md) / Dependency search and checks

# Find a starter for your Spring Boot version

[Install SpringKit](installation.md) v0.2.0 or later and [enter the application module](existing-projects.md#choose-the-module). The commands below require internet access and an Initializr-style build.

## Find and check a dependency

```sh
springkit deps search "Spring Web"
springkit deps check web
```

Search matches the Initializr ID, display name, category or available coordinate, ignoring case. Use the exact ID from the first column for checks and additions. For example, Spring Boot 4.2.1 returned this result.

```text
web  Spring Web  [Web]  offered · ID edit  org.springframework.boot:spring-boot-starter-webmvc
```

| Result | What to do |
| --- | --- |
| offered · ID edit | Preview the main starter. Check for an existing declaration before applying. |
| offered · manual review | Run `springkit deps check <id>` for scope, version, repository or BOM details. Review the build configuration manually. |
| not offered | Check the ID and Boot version. SpringKit does not substitute another version. |

For example, `springkit deps check cloud-config-client` can identify a Spring Cloud bill of materials (BOM). A runtime driver such as PostgreSQL also needs a different scope. SpringKit does not turn either case into a plain compile dependency by ID.

## Add the main starter

If Web is absent and the build supports ID editing, preview and apply in separate steps.

```sh
springkit deps add web
springkit deps add web --apply
git diff
```

ID additions require a simple compile-scope Boot starter with no extra version, BOM or repository, plus the Boot starter parent or the Gradle dependency management plugin. SpringKit adds only the main dependency. Initializr may also generate test starters, plugins or configuration. Review those separately and run your tests. To remove a starter, use its [full coordinate](existing-projects.md#preview-apply-and-undo).

## Review the current build

```sh
springkit deps check
```

The report compares recognized direct declarations with the version-specific catalog. For a pinned simple Boot starter it compares the explicit version with Boot. For other entries it uses an explicit catalog version when available. A difference merits review. It does not prove a runtime failure. An unverified entry may be a valid test dependency, third-party library or managed version.

This report does not resolve the dependency graph, execute the build or run the [advisory checks used during generation](init.md#release-and-advisory-checks). A successful report means the lookup completed. It does not certify the build.

## Troubleshooting

- **Cannot detect the Boot version.** Use a literal `X.Y.Z` in the Maven `org.springframework.boot:spring-boot-starter-parent` version or on the Gradle `org.springframework.boot` plugin line in a top-level multiline `plugins` block. Parent inheritance, aliases, variables and preview versions are outside this subset.
- **Initializr rejects the version or is unreachable.** SpringKit stops the lookup and leaves the file untouched. Use [offline inspection](existing-projects.md#inspect-direct-dependencies) to see the declarations.
- **Already declared.** Check the existing scope and version. A duplicate is refused even when the existing declaration is in another scope.

SpringKit sends the detected Boot version to [Spring Initializr](https://start.spring.io/). Search also loads the public metadata. Matching happens locally. The query, project files and dependency list stay on your machine.
