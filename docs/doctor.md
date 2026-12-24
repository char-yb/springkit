[SpringKit](../README.md) / Doctor

# Check a local development environment

The v0.4.0 preview requires a [source build](existing-projects.md#optional-source-build). Run Doctor from any directory. It prints one report and exits.

```sh
springkit doctor
springkit doctor --port 8081 --port 9090
springkit doctor --preset api
springkit doctor --redis 6379
```

| Check | What it means |
| --- | --- |
| Java and JDK compiler | Both `java -version` and `javac -version` should work for local JDK development. Check PATH and JAVA_HOME if either fails. |
| Gradle, Maven and Git | The installed commands must report versions. A missing global build tool can be fine if you use a wrapper or the other build tool. |
| Docker engine | The local daemon must report its server version through a Unix socket. Skip this warning if you do not use Docker. |
| Port | SpringKit briefly binds a TCP listener on 127.0.0.1 and releases it. Choose another port if it is busy. Availability can change after the check. |
| Redis | Only `--redis PORT` sends a PING to 127.0.0.1 and expects PONG. Authenticated or TLS-only instances can produce warnings. |

The default application port is 8080. Passing one or more `--port` options replaces that default. `--preset NAME` adds the [preset's Docker host ports](presets.md). Doctor warns when the application and a preset service request the same port, even if it is free. A port used by a running service is unavailable for a new binding even if that service is healthy.

Doctor runs tools from PATH in a temporary directory. Use a trusted PATH. It does not invoke project wrappers, run builds, start containers, install missing software or change project files. Version probes time out after four seconds per tool and three seconds per Docker command.

Warnings include a suggested next step. By default they leave the exit code at zero. Use `springkit doctor --strict` to return a failure on any warning, including missing optional tools. Invalid arguments and unreadable presets fail independently of strict mode.
