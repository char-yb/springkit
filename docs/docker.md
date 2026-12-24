[SpringKit](../README.md) / Local Docker services

# Choose your local services

**Available in the source build after v0.2.0.** [Build this checkout](existing-projects.md#optional-source-build), then enter your application directory. You can also try it in an empty folder.

Skip this command if your team already supplies a database, a Compose stack or Testcontainers. `springkit init` has no new setup step. SpringKit needs neither Docker nor internet access to generate the file. Starting services later requires a running Docker engine and Docker Compose with `--wait` support.

## Pick services interactively

Run `springkit docker` in a terminal. Nothing is selected initially. Click a service to toggle it or its port to edit it. Click the actions below the list to preview, save or go back. The mouse wheel moves through services and scrolls the preview.

| Key | Action |
| --- | --- |
| ↑ / ↓ | Move between services |
| Space | Select or deselect the highlighted service |
| P or → | Type a host port, then press Enter to select it |
| Enter | Preview the full Compose file. Use ↑ / ↓ to scroll |
| Y in preview | Save `compose.springkit.yaml` in the current directory |
| Esc | Leave the port editor or preview, then cancel from the list |

![PostgreSQL and Redis selected with host ports 15432 and 6379. MySQL and MongoDB remain off.](screenshots/docker.png)

## Or use one command

For PostgreSQL on host port 15432 and Redis on its usual port, preview the YAML first.

```sh
springkit docker postgres:15432 redis
```

Append `--apply` to save. The generator does not start containers. Run Compose yourself, use [local deployment](operations.md#use-a-compose-file), or launch an application configured to manage Compose.

```sh
springkit docker postgres:15432 redis --apply
docker compose -f compose.springkit.yaml up -d --wait
docker compose -f compose.springkit.yaml ps
```

Use any combination of the following services. Each service accepts an optional `:HOST_PORT`. Choose a unique free port between 1 and 65535. SpringKit checks local port availability at save time. Other processes can still take a port before startup.

| Service | Image | Default host port | Local connection |
| --- | --- | --- | --- |
| `postgres` | `postgres:17` | 5432 | Database and user `app` |
| `mysql` | `mysql:8.4` | 3306 | Database and user `app` |
| `redis` | `redis:8-alpine` | 6379 | No authentication |
| `mongo` | `mongo:7.0` | 27017 | Root user `app`, authentication database `admin` |

Ports are published on `127.0.0.1`. The database password defaults to `localdev` for disposable local development. To customize it, set `SPRINGKIT_POSTGRES_PASSWORD`, `SPRINGKIT_MYSQL_PASSWORD` or `SPRINGKIT_MONGO_PASSWORD` in the environment **before first startup**. Existing database volumes retain their initialized credentials. Do not use these defaults for shared or production systems.

## Connect Spring Boot

Choose one approach. SpringKit never edits your build, `.env` or application configuration.

**Spring Boot manages Compose.** If your application already includes `spring-boot-docker-compose` and the relevant client dependencies, point it to the [custom Compose file](https://docs.spring.io/spring-boot/reference/features/dev-services.html). For example, launch a Gradle application from the folder containing the file.

```sh
SPRING_DOCKER_COMPOSE_FILE=compose.springkit.yaml ./gradlew bootRun
```

For Maven, use `SPRING_DOCKER_COMPOSE_FILE=compose.springkit.yaml ./mvnw spring-boot:run`. Service connections depend on the Boot version and image. If you have an existing Compose integration, this setting selects the SpringKit file for this run.

**You manage Compose.** Start the services with the earlier command and configure only the clients you use. For the PostgreSQL and Redis example, use these settings in the shell that starts the app.

```sh
export SPRING_DATASOURCE_URL=jdbc:postgresql://127.0.0.1:15432/app
export SPRING_DATASOURCE_USERNAME=app
export SPRING_DATASOURCE_PASSWORD="${SPRINGKIT_POSTGRES_PASSWORD:-localdev}"
export SPRING_DATA_REDIS_HOST=127.0.0.1
export SPRING_DATA_REDIS_PORT=6379
```

For MySQL use `jdbc:mysql://127.0.0.1:3306/app` and the MySQL password. For MongoDB the default local URI is `mongodb://app:localdev@127.0.0.1:27017/app?authSource=admin`. Adjust host ports to match your selection.

## Stop and reuse

```sh
docker compose -f compose.springkit.yaml down
```

Named volumes survive this command. Running `up` again reuses them. Avoid `down --volumes` if you want to keep your data.

- **Existing configuration** — Standard Compose filenames are detected in the current directory. Review any overlap. The generated file stays separate and is never merged or overwritten. Edit it directly to change an image tag, service or port.
- **Multiple checkouts** — The generated Compose project name uses the directory name with a `springkit-` prefix. If two checkouts share that name, choose distinct project names with `docker compose -p my-unique-name -f compose.springkit.yaml …` for every command. Check any existing `COMPOSE_PROJECT_NAME` override before starting.
- **Docker unavailable** — Start your local engine and retry `docker compose -f compose.springkit.yaml up -d --wait`. There is no need to regenerate the file.
