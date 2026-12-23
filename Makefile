.PHONY: help harness-sync

help:
	@echo 'make harness-sync   Link the locally configured development harness'

harness-sync:
	@set -eu; \
	vault="$$(git config --local --get springkit.harness || true)"; \
	test -n "$$vault" && test -d "$$vault" && test -O "$$vault" || { echo 'No owner harness configured.' >&2; exit 1; }; \
	for file in AGENTS.md CLAUDE.md; do \
		test -f "$$vault/$$file" && test -O "$$vault/$$file" || { echo "Missing owner file: $$file" >&2; exit 1; }; \
		git check-ignore -q -- "$$file" || { echo "Refusing unprotected path: $$file" >&2; exit 1; }; \
		if test -L "$$file"; then \
			test "$$(readlink "$$file")" = "$$vault/$$file" || { echo "Link conflict: $$file" >&2; exit 1; }; \
		elif test -e "$$file"; then echo "File conflict: $$file" >&2; exit 1; fi; \
	done; \
	for file in AGENTS.md CLAUDE.md; do \
		test -L "$$file" || ln -s "$$vault/$$file" "$$file"; \
	done; \
	echo 'SpringKit harness linked.'
