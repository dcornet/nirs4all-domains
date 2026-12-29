# nirs4all-domains-bridge

The Python package converts datasets into explicit tasks for structural and
predictive analysis with nirs4all-domains.

Use `from nirs4all_domains import task_from_dataset` and call
`task_from_dataset(dataset, config)` with a chosen source, content version,
split and identity policy. The bridge checks the source and version, joins
records by identity and rejects a missing native split. Confirm sample
identity only when each sample ID represents a distinct physical object.
Otherwise provide the mapping to physical IDs and independence groups.

The `datasets` extra installs the dataset reader. The `predictive` extra adds
the Python SDK, DAG-ML and Methods for model evaluation. Analyses that call
the native CLI require a separate `n4domains` executable. Set
`N4DOMAINS_BIN` to its path.
