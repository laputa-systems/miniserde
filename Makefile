.PHONY: lint test clean

lint:
	CARGO_BUILD_WARNINGS=deny cargo check --workspace --all-targets

test:
	cargo test --workspace

clean:
	cargo clean
