"""Matched grouped comparison; fitting/selection/scoring belong to upstream providers."""
from __future__ import annotations

import math
import random
import time

from .dependence import development_rows, score_oof, state, validate_folds
from .providers import native_qualified
from .predictive import _fit_methods, group_folds
from .storage import fingerprint

PROTOCOL = "domains.multifamily.v0.1"


def validate_spec(spec):
    if spec["engine"] == "nirs4all":
        cfg = spec["config"]
        if (spec["model"] not in ("hard_aom_chain", "sparse_mkr") or cfg.get("cv_n_components", False)
                or len(cfg.get("lambdas", [])) != 1 or cfg["max_chain_depth"] != 1
                or cfg["primitive_bank"] != "compact" or cfg["rank"] > 32 or cfg["top_global"] > 8
                or set(spec["grid"]) - {"n_components"}):
            raise ValueError("UNQUALIFIED_FASTAOM_INTERNAL_SELECTION_OR_SEARCH_BUDGET")
    elif spec["engine"] == "methods":
        if spec["method"] not in ("models.regularized.ridge", "models.pls.pls_regression") or spec["preprocessing"] not in ("raw", "snv"):
            raise ValueError("UNQUALIFIED_NATIVE_PIPELINE")
    else:
        raise ValueError("UNQUALIFIED_ENGINE")
    if math.prod(len(v) for v in spec["grid"].values()) > 5:
        raise ValueError("CANDIDATE_BUDGET_EXCEEDED")


class NativePipeline:
    def __init__(self, steps):
        self.steps = steps

    def predict(self, x):
        for step in self.steps[:-1]:
            x = step.transform(x)
        return self.steps[-1].predict(x)


def inner_fit(rows, folds, spec, library, *, seed=17):
    from pathlib import Path
    from n4m._ffi import library_path
    validate_spec(spec)
    validate_folds(rows, folds)
    if not native_qualified():
        raise ValueError("QUALIFIED_NATIVE_PROVIDER_VERSIONS_REQUIRED")
    if Path(library).resolve() != Path(library_path()).resolve():
        raise ValueError("IDENTICAL_NATIVE_LIBRARY_REQUIRED_FOR_FITTING_AND_SCORING")
    if spec["engine"] == "nirs4all":
        raise ValueError("QUALIFIED_NIRS4ALL_VERSION_REQUIRED: FastAOM left nirs4all in 1.11")
    started = time.perf_counter()
    steps, hashes, selection = _fit_methods(rows, folds, library, seed, spec["method"], spec["grid"], spec["preprocessing"])
    parameter = "alpha" if "ridge" in spec["method"] else "n_components"
    return NativePipeline(steps), {"selected": {parameter: getattr(steps[-1], parameter)},
        "artifact_sha256": hashes, "native_fit_lineage_verified": True,
        **selection, "fit_and_selection_seconds": time.perf_counter() - started, "events": [], "failures": []}


def freeze_evaluation(task, designs, specs, parent_evidence_id):
    rows = development_rows(task)
    for folds in designs.values():
        validate_folds(rows, folds)
    for spec in specs:
        validate_spec(spec)
    manifest = {"protocol_version": PROTOCOL, "parent_evidence_id": parent_evidence_id,
        "selection_basis": "alpha.9 qualification evidence fixed before new estimator scores",
        "context": task["context"], "development_input_sha256": fingerprint(rows),
        "target_unit": task.get("target_unit"), "specifications": specs, "outer_designs": designs,
        "inner_designs": {key: {f["fold_id"]: group_folds([r for r in rows if r["physical_sample_id"] in set(f["train_sample_ids"])],
                   3, 17, f["fold_id"]+":inner") for f in folds["folds"]} for key, folds in designs.items()},
        "purposes": ["within_population_estimator_comparison", "structure_sensitive_challenge"],
        "low_dependence": state(reason="UNDERPOWERED_CEREAL_TRANSFER_AND_UNAVAILABLE_INTERVENTIONS"),
        "test_target_accessed": False}
    return {**manifest, "evaluation_id": fingerprint(manifest)}


def compare_design(task, frozen, design, spec, library):
    if frozen["evaluation_id"] != fingerprint({k: v for k, v in frozen.items() if k != "evaluation_id"}):
        raise ValueError("FROZEN_EVALUATION_DIGEST_MISMATCH")
    rows = development_rows(task)
    if frozen["development_input_sha256"] != fingerprint(rows) or frozen["context"] != task["context"] or spec not in frozen["specifications"]:
        raise ValueError("FROZEN_CONTENT_OR_SPECIFICATION_MISMATCH")
    folds = frozen["outer_designs"][design]
    validate_folds(rows, folds)
    by_id = {r["physical_sample_id"]: r for r in rows}
    oof, lineage = [], []
    for fold in folds["folds"]:
        train = [by_id[s] for s in fold["train_sample_ids"]]
        valid = [by_id[s] for s in fold["validation_sample_ids"]]
        inner = frozen["inner_designs"][design][fold["fold_id"]]
        try:
            fitted, trace = inner_fit(train, inner, spec, library)
            began = time.perf_counter()
            pred = fitted.predict([r["x"] for r in valid]).reshape(-1).tolist()
            prediction_seconds = time.perf_counter()-began
            if len(pred) != len(valid) or not all(map(math.isfinite, pred)):
                raise ValueError("NONFINITE_OR_INCOMPLETE_OUTER_PREDICTIONS")
            oof.extend({"physical_sample_id": r["physical_sample_id"], "component_id": r["independence_group"],
                "fold_id": fold["fold_id"], "y": r["y"], "prediction": p} for r, p in zip(valid, pred, strict=True))
            lineage.append({"fold_id": fold["fold_id"], "train_ids_sha256": fingerprint(fold["train_sample_ids"]),
                "inner_fold_set_sha256": fingerprint(inner), "prediction_seconds": prediction_seconds, **trace})
            del fitted
        except Exception as error:
            return {**state(reason=f"{type(error).__name__}:{error}", status="failed"),
                    "failed_fold_id": fold["fold_id"], "completed_folds": lineage, "partial_oof_count": len(oof)}
    oof.sort(key=lambda r: r["physical_sample_id"])
    return state({"specification": spec, "evaluation_id": frozen["evaluation_id"], "design_id": design,
        "oof": oof, "scores": score_oof(oof, "prediction"), "lineage": lineage,
        "test_target_accessed": False})


def paired_contrast(vectors, coefficients, *, draws=100, seed=17):
    """One component draw for every vector; all RMSE calculations use Methods."""
    from n4m.metrics.scoring import rmse
    if len(vectors) != len(coefficients) or not vectors:
        raise ValueError("CONTRAST_ARITY_MISMATCH")
    keyed = [{r["physical_sample_id"]: r for r in vector} for vector in vectors]
    if any(len(k) != len(v) for k, v in zip(keyed, vectors, strict=True)) or any(set(k) != set(keyed[0]) for k in keyed):
        raise ValueError("MATCHED_PHYSICAL_IDS_REQUIRED")
    for s in keyed[0]:
        if any((k[s]["component_id"], k[s]["y"]) != (keyed[0][s]["component_id"], keyed[0][s]["y"]) for k in keyed):
            raise ValueError("MATCHED_COMPONENT_AND_REFERENCE_IDENTITIES_REQUIRED")
    groups = {}
    for s, row in sorted(keyed[0].items()):
        groups.setdefault(row["component_id"], []).append(s)
    def evaluate(ids):
        y = [keyed[0][s]["y"] for s in ids]
        return sum(c*float(rmse(y, [k[s]["prediction"] for s in ids])) for c, k in zip(coefficients, keyed, strict=True))
    keys, rng, values, memberships, failures = sorted(groups), random.Random(seed), [], [], []
    for draw in range(draws):
        sample = [rng.choice(keys) for _ in keys]
        memberships.append(sample)
        try:
            value = evaluate([s for g in sample for s in groups[g]])
            if not math.isfinite(value):
                raise ValueError("NONFINITE_NATIVE_CONTRAST")
            values.append(value)
        except (ValueError, RuntimeError) as error:
            failures.append({"draw": draw, "reason": str(error)})
    ci = [sorted(values)[math.ceil(q*len(values))-1] for q in (.025, .975)] if len(values) >= 100 and len(keys) >= 10 else None
    return {"estimate": state(evaluate(sorted(keyed[0]))), "interval_95": state(ci) if ci else state(reason="REQUIRES_100_SUCCESSFUL_DRAWS_AND_10_COMPONENTS"),
        "requested": draws, "successful": len(values), "failures": failures, "seed": seed,
        "n_samples": len(keyed[0]), "n_components": len(keys), "component_membership_sha256": fingerprint(groups),
        "paired_draw_membership_sha256": fingerprint(memberships), "coefficients": coefficients,
        "conditioning": "Frozen OOF; observed context-block variation only; excludes refit and unseen-category uncertainty"}
