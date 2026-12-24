[SpringKit](../README.md) / Local operations

# Run and operate a local Spring Boot application

[Build the current checkout](existing-projects.md#optional-source-build) to try these commands. They are not in v0.2.0. Nothing here is required by `springkit init`. Use only trusted projects. Wrappers, build scripts, Dockerfiles, images and Compose files can execute code.

## Run or build

Enter the application module containing one `pom.xml`, `build.gradle` or `build.gradle.kts`. SpringKit prefers the wrapper in that directory and otherwise uses `mvn` or `gradle` on PATH. Use a JDK compatible with the project.

```sh
springkit run --profile local --port 8081 --dry-run
springkit run --profile local --port 8081
```

This runs `bootRun` or `spring-boot:run` in the foreground. Ctrl+C stops it. Optional flags set `SPRING_PROFILES_ACTIVE` and `SERVER_PORT` for the child process. Omit them to keep the project's configuration.

Choose one build. Add `--dry-run` to preview the command without invoking the build tool or Docker.

| Goal | Command | What runs |
| --- | --- | --- |
| Executable JAR | `springkit build` | Gradle `bootJar` or Maven `package` |
| Image via Spring Boot Buildpacks | `springkit build --image demo:v1` | Gradle `bootBuildImage` or Maven `spring-boot:build-image` |
| Image via a Dockerfile | `springkit build --image demo:v1 --dockerfile Dockerfile` | JAR build, then Docker build with the module as its context |

Image builds need a local Docker engine and may download base images or build tools. Choose a new tag for each version you want to distinguish. Use a suitable `.dockerignore` to exclude unrelated files and credentials from the Docker build context. The Dockerfile path uses one application JAR in `build/libs` or `target`, ignoring plain, sources and Javadoc JARs. If multiple candidates remain, review stale build outputs.

## Generate optional files

```sh
springkit generate dockerfile --java 21
springkit generate dockerfile --java 21 --apply
springkit generate actions --java 21
springkit generate actions --java 21 --apply
```

Preview any file before saving it. Existing files are never replaced. Choose Java 17, 21 (default) or 25 to match your project.

- `Dockerfile` uses a Temurin runtime and a non-root user. The Dockerfile build command passes the selected JAR as `JAR_FILE`.
- `.github/workflows/springkit.yml` runs Gradle `build` or Maven `verify` on manual dispatch. Generate it at the repository root for a single-module project. Review wrapper paths and adapt the working directory for a monorepo. SpringKit does not commit the file, dispatch the workflow, push an image or deploy from CI.

## Deploy a local image

Run `springkit deploy` in an interactive terminal to choose an image or a Compose file. Press Enter at the first prompt to cancel. The image prompt assumes container port 8080. For other ports, use flags.

```sh
springkit deploy --image demo:v1 --port 8081 --container-port 8080 --profile local --health
springkit deploy --image demo:v1 --port 8081 --container-port 8080 --profile local --health --apply
```

Use an image that already exists locally. The host binding is `127.0.0.1`. The application must listen on the container interface. The host and container ports both default to 8080. The optional profile applies inside the new container.

A confirmed deployment creates a candidate, stops the current SpringKit app for this directory and starts the candidate. Expect a short interruption. SpringKit checks TCP connectivity for up to 45 seconds. TCP alone does not establish application health. Add `--health` to require `UP` at `/actuator/health` on the published port. A failed startup triggers an attempt to restart the previous container. If Docker itself becomes unavailable, inspect the containers after recovery.

## Use a Compose file

```sh
springkit deploy --compose compose.springkit.yaml
springkit deploy --compose compose.springkit.yaml --apply
springkit logs --compose compose.springkit.yaml --follow
docker compose -f compose.springkit.yaml down
```

This invokes `docker compose -f FILE up -d --wait` on confirmation. [The optional Docker generator](docker.md) creates supporting services only. To deploy your application alongside them, supply a Compose file that defines it. Compose controls port bindings, environment, project names, volumes and replacement behavior. Review those settings before applying. SpringKit leaves Compose history and rollback to Compose users.

## Monitor a local application

```sh
springkit status --port 8081
springkit monitor --port 8081
```

![The monitor shows order-api reporting UP, along with CPU usage, JVM memory and HTTP request metrics.](screenshots/monitor.png)

These commands can observe any local Spring Boot app exposing Actuator over HTTP on `127.0.0.1`. The default port is 8080. Use `--path /manage` for a custom base path. No redirects or HTTP proxies are used. SpringKit does not add Actuator, change authentication or expose endpoints for you.

- `health` supplies overall status and available components such as database and Redis. A readable DOWN response is displayed as DOWN. The command exit code indicates whether a report could be read.
- `info` supplies build name and version when present. [Actuator metrics](https://docs.spring.io/spring-boot/reference/actuator/metrics.html) supply process uptime, CPU, JVM memory used, request count and cumulative mean latency. A dash indicates unavailable data.
- `monitor` waits two seconds between samples and estimates requests per second from counter differences. Requests to Actuator itself may be included. Use the arrow keys or mouse wheel to scroll. Press Q or Esc, or click **Quit** at the bottom to leave. If health is unavailable, check the local port, base path and access policy.

## Read logs and recover a previous deployment

Run these in the same directory used for the single-image deployment.

```sh
springkit logs --tail 200
springkit logs --follow --level error
springkit history
springkit rollback
springkit rollback --apply
```

Logs default to the last 100 lines of the running container. Filtering matches the first standard level token (TRACE, DEBUG, INFO, WARN or ERROR) per line. Omit the filter to retain stack traces. For a foreground `springkit run`, read the launching terminal.

History comes from Docker containers labeled for this directory. The active container is marked with `*`. Stopped attempts remain available for diagnosis. Use `springkit rollback --to ID` with an ID from history to preview a specific target, then append `--apply` to restore it. Without an ID, rollback selects the current container's recorded predecessor.

Rollback restarts a retained container with its original settings. It cannot undo database migrations or volume changes. Moving the checkout changes the directory identity. Use `docker stop ID` to stop an app and `docker rm ID` only when you no longer need that stopped container or its logs. Removing it also removes the rollback target.
