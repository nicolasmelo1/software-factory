//! Mutation fixtures: the smallest repository that violates each rule, and
//! the smallest repair that clears it.
//!
//! These are the reason to trust anything else in this tool. A rule with a
//! typo in its query, a glob that matches nothing, or a scope that excludes
//! the source tree passes silently and looks exactly like a rule that works.
//! `sf verify` runs every enabled rule against its fixture and fails if the
//! rule does not fire — and, where the fixture carries a `fixed:` variant,
//! fails again if the repair does not clear it.
//!
//! The `fixed:` half is the escape log's cold start. An escape log is empty
//! until somebody has been stuck, so the log's worked example has to come
//! from somewhere on the first run; proving a repair in the binary means every
//! rule ships with a verified before and after from day one, and `sf check`'s
//! escape ladder has an example to hand over that the tool itself proved.

pub struct Fixture {
    pub rule: &'static str,
    /// Extra policy for the fixture's own mini-repo, merged under `rules:`.
    pub policy_extra: &'static str,
    /// Other rules the fixture needs switched on to be a coherent repository —
    /// the meta rules are about other rules, so they need one to be about.
    pub extra_rules: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

/// The filename a fixture uses for the files its repair overlays. Kept out of
/// the scanned tree by `policy::ALWAYS_SKIP`.
pub const REPAIR_FILE: &str = ".repair.json";

/// Repairs that `sf verify` overlays on a fixture copy to prove the finding
/// clears. A rule with an entry here cannot pass verify if its repair regresses.
pub const REPAIRS: &[(&str, &[(&str, &str)])] = &[(
    "L6.CI_JOBS_STAY_WITHIN_TIME_BUDGET",
    &[(
        ".software-factory/ci-timings.json",
        "{\n  \"schema_version\": 1,\n  \"jobs\": {\n    \"e2e\": { \"p50_seconds\": 850 }\n  }\n}\n",
    )],
)];

pub fn repair_for(rule: &str) -> Option<&'static [(&'static str, &'static str)]> {
    REPAIRS
        .iter()
        .find(|(id, _)| *id == rule)
        .map(|(_, files)| *files)
}

pub const FIXTURES: &[Fixture] = &[
    Fixture {
        rule: "L0.EXCEPTIONS_HAVE_ONE_HOME",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/orders/service.py",
                "class OrderRejectedError(Exception):\n    \"\"\"Defined in a service instead of the domain's errors module.\"\"\"\n",
            ),
            (
                "src/orders/service.ts",
                "// Defined in a service instead of the domain's errors module.\nexport class OrderRejectedError extends Error {}\n",
            ),
            (
                "src/orders/service.go",
                "package orders\n\n// Defined in a service instead of the domain's errors module.\ntype OrderRejectedError struct {\n\tReason string\n}\n",
            ),
            (
                "src/orders/service.rs",
                "// Defined in a service instead of the domain's errors module.\npub enum OrderRejectedError {\n    OutOfStock,\n}\n",
            ),
            (
                "src/orders/service.rb",
                "# Defined in a service instead of the domain's errors module.\nclass OrderRejectedError < StandardError\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L0.PERSISTENCE_STAYS_IN_REPOSITORIES",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/orders/controllers/get_order.py",
                "def get_order(order_id, db):\n    return db.execute(\"select * from orders where id = %s\", order_id)\n",
            ),
            (
                "src/orders/controllers/get_order.ts",
                "export async function getOrder(orderId: string) {\n  return db.query(\"select * from orders where id = $1\", [orderId]);\n}\n",
            ),
            (
                "src/orders/controllers/get_order.go",
                "package controllers\n\nfunc GetOrder(orderID string) (*Order, error) {\n\treturn db.Query(\"select * from orders where id = $1\", orderID)\n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L0.ONE_ENTRYPOINT_PER_FILE",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/orders/controllers/orders.py",
                "@router.get(\"/orders\")\ndef list_orders():\n    ...\n\n\n@router.post(\"/orders\")\ndef create_order():\n    ...\n",
            ),
            (
                "src/orders/controllers/orders.ts",
                "router.get(\"/orders\", listOrders);\nrouter.post(\"/orders\", createOrder);\n",
            ),
            (
                "src/orders/handlers/orders.go",
                "package handlers\n\nfunc Register(r *gin.Engine) {\n\tr.GET(\"/orders\", listOrders)\n\tr.POST(\"/orders\", createOrder)\n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L0.NO_CROSS_LAYER_IMPORT",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/app/main.py",
                "from billing._internal.rates import compute\n\n\ndef price(order):\n    return compute(order)\n",
            ),
            (
                "src/app/main.ts",
                "import { compute } from \"../billing/_internal/rates\";\n\nexport const price = (order: Order) => compute(order);\n",
            ),
            (
                "src/app/main.go",
                "package app\n\nimport \"example.com/billing/internal/rates\"\n\nfunc Price(o Order) int {\n\treturn rates.Compute(o)\n}\n",
            ),
            (
                "src/app/main.rs",
                "use billing::internal::rates::compute;\n\npub fn price(order: &Order) -> u64 {\n    compute(order)\n}\n",
            ),
            (
                "src/app/main.rb",
                "require_relative \"../billing/_internal/rates\"\n\ndef price(order)\n  compute(order)\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L1.COMPLEXITY_CEILING",
        policy_extra: "        max: 4\n",
        extra_rules: "",
        files: &[
            (
                "src/pricing.py",
                "def price(order):\n    total = 0\n    if order.a:\n        total += 1\n    if order.b:\n        total += 1\n    if order.c:\n        total += 1\n    if order.d:\n        total += 1\n    if order.e:\n        total += 1\n    return total\n",
            ),
            (
                "src/pricing.rb",
                "def price(order)\n  total = 0\n  total += 1 if order.a\n  total += 1 if order.b\n  total += 1 if order.c\n  total += 1 if order.d\n  total += 1 if order.e\n  total\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L1.COMMENT_STAYS_SUCCINCT",
        policy_extra: "        max: 3\n",
        extra_rules: "",
        files: &[
            // Four lines where three are allowed, then a shorter run that must
            // stay quiet. A fixture that only carries the violation cannot
            // tell a rule that fires correctly from one that fires always.
            (
                "src/settings.yaml",
                "# The retry budget is per attempt, not per job, because a job\n# that lost its lease has already consumed the attempt it was\n# leased for, and counting it twice turns a single slow worker\n# into an outage that looks like a retry storm.\nretries: 3\n\n# Per attempt.\ntimeout: 30\n",
            ),
            (
                "src/notes.py",
                "# One reason per line, four lines deep, which is one more than\n# this fixture's ceiling allows and therefore the finding this\n# rule exists to produce. The run below stays under it, so a rule\n# that fired unconditionally would be caught here too.\nVALUE = 1\n\n# Kept small on purpose.\nOTHER = 2\n",
            ),
        ],
    },
    Fixture {
        rule: "L1.INDIRECTION_EARNS_ITS_NAME",
        policy_extra: "",
        extra_rules: "",
        files: &[
            // The hop and, under it, a wrapper that renames. A fixture that
            // only carried the violation could not tell a rule that fires
            // correctly from one that fires always.
            (
                "src/services/compressions.ts",
                "import { insertCompression as insertCompressionDb, queryCompressionRows } from \"@db\";\n\nexport async function insertCompression(data: CompressionInsertData) {\n  return await insertCompressionDb(data);\n}\n\nexport async function listCompressions(reportId: number) {\n  return queryCompressionRows(reportId);\n}\n",
            ),
            (
                "src/services/pricing.py",
                "from db import price as _price\n\n\ndef price(order):\n    return _price(order)\n",
            ),
            (
                "src/services/pricing.rs",
                "use crate::db::price as price_row;\n\npub fn price(order: &Order) -> Money {\n    price_row(order)\n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L1.NO_BLANKET_SUPPRESSION",
        policy_extra: "",
        extra_rules: "",
        files: &[
            ("src/legacy.py", "import os  # noqa\n"),
            // The violation and the accepted form together: `all` turns the
            // line off, a named cop does not. If the `unless` ever stops
            // matching, the second line starts producing a finding here,
            // which is the only way a fixture can be about a rule staying
            // quiet.
            (
                "src/legacy.rb",
                "require \"json\" # rubocop:disable all\n\n# Parsed by hand upstream; TICKET-88 removes the branch.\ndef parse(raw) # rubocop:disable Metrics/AbcSize\n  JSON.parse(raw)\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L1.SKIPPED_TESTS_STATE_A_REASON",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "tests/test_billing.py",
                "@pytest.mark.skip()\ndef test_refund_is_idempotent():\n    ...\n",
            ),
            // Two skips on purpose: the first is the violation, the second is
            // the accepted form. If the `unless` query ever stops matching,
            // the second one starts producing a finding here — which is the
            // only way a fixture can be about a rule staying quiet.
            (
                "tests/billing.test.ts",
                "describe(\"refunds\", () => {\n  it.skip(\"is idempotent\", () => {});\n\n  // Flaky against the sandbox gateway; back when TICKET-4711 lands.\n  it.skip(\"settles twice\", () => {});\n});\n",
            ),
            (
                "tests/billing_test.go",
                "package billing\n\nimport \"testing\"\n\nfunc TestRefundIsIdempotent(t *testing.T) {\n\tt.Skip()\n}\n",
            ),
            (
                "tests/billing.rs",
                "#[test]\n#[ignore]\nfn refund_is_idempotent() {\n    assert!(true);\n}\n",
            ),
            (
                "spec/billing_spec.rb",
                "RSpec.describe Billing do\n  it \"refunds are idempotent\" do\n    skip\n  end\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L1.NO_UNTYPED_ESCAPE_HATCH",
        policy_extra: "",
        extra_rules: "",
        // One file per language the rule's patterns are now scoped to, so a
        // restriction that accidentally excludes a pattern's own language —
        // the same mistake this rule exists to catch one level up — cannot
        // hide behind the other files still tripping the rule overall.
        files: &[
            (
                "src/payload.py",
                "from typing import Any\n\n\ndef handle(event: dict) -> Any:\n    return event\n",
            ),
            (
                "src/handler.ts",
                "function handle(event: any): any {\n  return event;\n}\n",
            ),
            (
                "src/handler.go",
                "package payload\n\nfunc Handle(event interface{}) interface{} {\n\treturn event\n}\n",
            ),
            (
                "src/handler.rs",
                "fn parse(raw: &str) -> i64 {\n    raw.parse::<i64>().unwrap()\n}\n",
            ),
            (
                "src/payload.rb",
                "# typed: strict\n\nsig { params(event: T.untyped).returns(T.untyped) }\ndef handle(event)\n  event\nend\n",
            ),
            (
                "sig/payload.rbs",
                "class Payload\n  def handle: (untyped event) -> untyped\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L2.GENERATED_FILES_ARE_LOCKED",
        policy_extra: "        scope: [\"generated/**\"]\n        lock_file: \".software-factory/locks/generated.lock.json\"\n",
        extra_rules: "",
        files: &[
            ("generated/schema.json", "{\"version\": 2}\n"),
            (
                ".software-factory/locks/generated.lock.json",
                "{\n  \"schema_version\": 1,\n  \"files\": {\n    \"generated/schema.json\": \"0000000000000000000000000000000000000000000000000000000000000000\"\n  }\n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L2.DEPENDENCIES_CHANGE_DELIBERATELY",
        policy_extra: "        scope: [\"package.json\"]\n        lock_file: \".software-factory/locks/dependencies.lock.json\"\n",
        extra_rules: "",
        files: &[
            (
                "package.json",
                "{\n  \"dependencies\": {\n    \"left-pad\": \"^1.3.0\"\n  }\n}\n",
            ),
            (
                ".software-factory/locks/dependencies.lock.json",
                "{\n  \"schema_version\": 1,\n  \"files\": {}\n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L2.DERIVED_ARTIFACTS_MATCH_THEIR_SOURCE",
        // Fires either way: without --allow-commands because a check that did
        // not run is not a check that passed, and with it because the command
        // fails. `sf verify --allow-commands` exercises the second path.
        policy_extra: "        run: \"exit 1\"\n",
        extra_rules: "",
        files: &[("generated/schema.json", "{\"version\": 1}\n")],
    },
    Fixture {
        rule: "L2.NO_PERMANENT_EXCEPTION",
        policy_extra: "",
        extra_rules: "",
        files: &[(
            ".software-factory/ratchet.yaml",
            "version: 1\nrules:\n  L1.NO_BLANKET_SUPPRESSION:\n    review_by: '2020-01-01'\n    allow:\n      - src/legacy.py:deadbeefdead\n",
        )],
    },
    Fixture {
        rule: "L3.GATE_HAS_FRESH_EVIDENCE",
        policy_extra: "",
        extra_rules: "",
        // A complete-looking run whose report observes nothing. The digests
        // are sealed after this fixture is generated, so the mutation reaches
        // the assertion floor rather than the older missing-evidence paths.
        files: &[
            (
                "src/checkout/charge.py",
                "def charge(order):\n    \"\"\"Inside the activation path the evidence certifies.\"\"\"\n",
            ),
            (
                "evidence/checkout-run.json",
                "{\n  \"scenario\": \"checkout\",\n  \"status\": \"passed\",\n  \"goal\": \"Buy an item as a guest\",\n  \"assertions\": []\n}\n",
            ),
            (
                "evidence/checkout.json",
                "{\n  \"schema_version\": 1,\n  \"gate\": \"checkout\",\n  \"implementation_sha256\": \"8be5bb73c2645f3f97c371e7e062ece5207b1a43fe6bb346eb23cddb62b812a4\",\n  \"runs\": [\n    {\n      \"scenario\": \"checkout\",\n      \"status\": \"passed\",\n      \"actor\": \"a browser driver\",\n      \"report\": \"evidence/checkout-run.json\",\n      \"report_sha256\": \"4660d3023be85f67be2269b691218c00f6f2ccd4f23593b67539ba25820de825\",\n      \"required_assertions\": []\n    }\n  ]\n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L4.DOC_LINKS_RESOLVE",
        policy_extra: "",
        extra_rules: "",
        files: &[(
            "docs/architecture.md",
            "# Architecture\n\nSee [the pricing module](../src/pricing/README.md).\n",
        )],
    },
    Fixture {
        rule: "L4.ROOT_FILES_ARE_DECLARED",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (".allowed-root-files", "README.md\n"),
            (
                "NOTES.md",
                "# Notes\n\nScratch context that should have been a plan or a PR body.\n",
            ),
            ("README.md", "# Fixture\n"),
        ],
    },
    Fixture {
        rule: "L4.EVERY_RULE_HAS_A_WHY",
        policy_extra: "",
        extra_rules: "",
        files: &[(
            "docs/rules.md",
            "# Rules\n\nThis repository enforces L9.NOT_A_REAL_RULE, which does not exist.\n",
        )],
    },
    Fixture {
        rule: "L4.PLAN_DECLARES_EXIT_CONDITION",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "plans/next-steps.md",
                "# Next steps\n\nNothing ordered yet.\n",
            ),
            (
                "plans/rewrite-checkout.md",
                "# Rewrite checkout\n\nWe will rewrite checkout.\n",
            ),
        ],
    },
    Fixture {
        rule: "L4.PLAN_CRITERION_NAMES_ITS_CHECK",
        policy_extra: "",
        extra_rules: "",
        files: &[(
            "plans/rewrite-checkout.md",
            "# Rewrite checkout\n\nExit condition: the new checkout serves live traffic.\n\n\
             ## Acceptance criteria\n\n\
             - [ ] A guest can complete a purchase without an account.\n\
             - [ ] Refunds reconcile against the ledger.\n      (proof: test:tests/test_refunds.py)\n",
        )],
    },
    Fixture {
        rule: "L4.PLAN_IS_A_LINKED_DECLARATION",
        policy_extra: "        mechanisms: \"docs/mechanisms.yaml\"\n        max_words: 12\n        max_body_lines: 2\n        require_declaration: true\n",
        extra_rules: "",
        // One shape per refusal: prose with no declaration, a criterion
        // naming no source and an orphan source, a key the declaration does
        // not carry, a crossing with no proof, a touched mechanism never
        // crossed, a sentence past the word ceiling and prose past the body
        // ceiling. The control plan is linked and must stay quiet.
        //
        // `plans/drifted.md` is linked too, and quiet here: `sf verify` runs a
        // fixture with no changed set. Read against a change that also edits
        // `src/sessions/guest.py`, which it never declared, it is
        // `untouched` and `uncrossed:sessions`; the unit test in
        // `checks::plan_declaration` reads it that way, and repairs it.
        files: &[
            (
                "docs/mechanisms.yaml",
                "mechanisms:\n  - id: ledger\n    says: every refund lands in the ledger\n    paths: [\"src/ledger/**\"]\n  - id: sessions\n    says: a guest has a session\n    paths: [\"src/sessions/**\"]\n",
            ),
            ("src/ledger/post.py", "def post(entry):\n    return entry\n"),
            ("src/sessions/guest.py", "def guest():\n    return None\n"),
            (
                "plans/prose.md",
                "# Prose\n\nExit condition: checkout serves traffic.\n",
            ),
            (
                "plans/unlinked.md",
                "---\nsources:\n  - { id: S1, kind: decision }\n  - { id: S2, kind: ticket }\ncriteria:\n  - { id: A1, statement: a guest pays, proof: \"test:tests/pay.py\" }\n  - { id: A2, statement: a refund posts, proof: \"test:tests/refund.py\", sources: [S1] }\nnotes: context nobody owns\nexit: checkout serves traffic\n---\n# Unlinked\n",
            ),
            (
                "plans/uncrossed.md",
                "---\nsources:\n  - { id: S1, kind: decision }\ntouches: [\"src/ledger/**\", \"src/sessions/guest.py\"]\ncriteria:\n  - { id: A1, statement: a refund posts to the ledger, proof: \"test:tests/refund.py\", sources: [S1] }\ncrosses:\n  - { mechanism: ledger, answer: works }\nexit: refunds post\n---\n# Uncrossed\n",
            ),
            (
                "plans/wordy.md",
                "---\nsources:\n  - { id: S1, kind: decision }\ncriteria:\n  - { id: A1, statement: a guest who has never signed in before can complete a whole purchase without an account, proof: \"test:tests/pay.py\", sources: [S1] }\nexit: checkout serves traffic\n---\n# Wordy\n\nFirst line of context.\nSecond line of context.\nThird line of context.\n",
            ),
            (
                "plans/drifted.md",
                "---\nsources:\n  - { id: S1, kind: decision }\ntouches: [\"src/ledger/post.py\"]\ncriteria:\n  - { id: A1, statement: a refund posts to the ledger, proof: \"test:tests/refund.py\", sources: [S1] }\ncrosses:\n  - { mechanism: ledger, answer: works, proof: \"test:tests/refund.py\" }\nexit: refunds post\n---\n# Drifted\n",
            ),
            (
                "plans/linked.md",
                "---\nsources:\n  - { id: S1, kind: decision, said: refunds post to the ledger }\ntouches: [\"src/ledger/post.py\"]\ncriteria:\n  - { id: A1, statement: a refund posts to the ledger, proof: \"test:tests/refund.py\", sources: [S1] }\ncrosses:\n  - { mechanism: ledger, answer: works, proof: \"test:tests/refund.py\" }\ncut:\n  - partial refunds\nexit: refunds post\n---\n# Linked\n\nRefunds never reached the ledger.\n",
            ),
        ],
    },
    Fixture {
        rule: "L4.PLAN_PROOF_BUDGET",
        policy_extra: "",
        extra_rules: "",
        // Three independent shapes: no criterion at all, debt over 60%, and
        // a control at 50% that must stay quiet.
        files: &[
            (
                "plans/floor.md",
                "# Floor\n\nExit condition: this plan has a criterion.\n",
            ),
            (
                "plans/ceiling.md",
                "# Ceiling\n\nExit condition: this plan is split.\n\n## Acceptance criteria\n\n- [ ] First debt. (proof: deferred:not designed)\n- [ ] Second debt. (proof: unspecified:not designed)\n- [ ] A proof. (proof: test:tests/proof.rs)\n",
            ),
            (
                "plans/within-budget.md",
                "# Within budget\n\nExit condition: this plan stays defined.\n\n## Acceptance criteria\n\n- [ ] Debt. (proof: deferred:not designed)\n- [ ] A proof. (proof: test:tests/proof.rs)\n",
            ),
        ],
    },
    Fixture {
        rule: "L4.CLAIM_CITES_ITS_EVIDENCE",
        policy_extra: "",
        extra_rules: "",
        files: &[("docs/landing.md", A_PAGE_THAT_PROMISES)],
    },
    Fixture {
        rule: "L4.RULE_PROSE_NAMES_A_REAL_COMMAND",
        policy_extra: "",
        // The rule is about other rules' prose, so the fixture needs one to be
        // about: a local rule whose `fix` sends the reader to a subcommand that
        // never existed. This is the exact drift that produced the rule.
        extra_rules: "  L4.LOCAL_RULE_WITH_A_DEAD_COMMAND:\n    enabled: true\n",
        files: &[(
            ".software-factory/rules/local-rule.yaml",
            RULE_NAMING_A_DEAD_COMMAND,
        )],
    },
    Fixture {
        rule: "L3.GATE_COVERS_THE_PLAN",
        policy_extra: "",
        extra_rules: "",
        files: &[(
            "plans/rewrite-checkout.md",
            "# Rewrite checkout\n\nExit condition: the new checkout serves live traffic.\n\n\
             ## Acceptance criteria\n\n\
             - [ ] A guest can complete a purchase without an account.\n      \
             (proof: deferred:the checkout assertion has not been designed)\n",
        )],
    },
    Fixture {
        rule: "L3.GATE_PLAN_NOT_IN_THE_QUEUE",
        policy_extra: "",
        extra_rules: "",
        // The gate points its criteria document back into the directory the
        // plan-cadence rules police. `plans_dir` is declared, so the rule's
        // predicate is decidable, and the weld is exactly the shape this
        // repository carried before this rule existed.
        files: &[
            (
                "plans/rewrite-checkout.md",
                "# Rewrite checkout\n\nExit condition: the new checkout serves live traffic.\n\n## Acceptance criteria\n\n- [ ] A guest can complete a purchase without an account.\n      (proof: deferred:the checkout assertion has not been designed)\n",
            ),
            (
                "docs/design/rewrite-checkout.md",
                "# Rewrite checkout (design note)\n\nThe criteria document the gate will be repointed at. Present so the\nfixture is a repository whose `plans/` and `docs/design/` both exist.\n",
            ),
        ],
    },
    Fixture {
        rule: "L5.EVERY_CHECK_HAS_A_MUTATION_TEST",
        policy_extra: "",
        // A second rule with no fixture of its own is what this must notice.
        extra_rules: "  L1.NO_BLANKET_SUPPRESSION:\n    enabled: true\n",
        files: &[(
            "src/app.py",
            "print('a repo enabling rules with nothing proving they fire')\n",
        )],
    },
    Fixture {
        rule: "L5.EVERY_PROPERTY_HAS_A_FALSIFIER",
        // The property is a shell script so the fixture runs anywhere `sh`
        // does; a real one is a proptest, Hypothesis or fast-check test
        // reading the same variable. One plan per refusal, and a control
        // whose property passes as it is and fails with its falsifier
        // planted, which must stay quiet. Without `--allow-commands` the
        // two refusals that need nothing run still trip the rule.
        policy_extra: "        run: 'sh \"$SF_PROPERTY\"'\n",
        extra_rules: "",
        files: &[
            ("props/total.sh", A_PROPERTY_THAT_CAN_FAIL),
            ("props/vacuous.sh", A_PROPERTY_THAT_CANNOT_FAIL),
            (
                "plans/unnamed.md",
                "# Unnamed\n\nExit condition: totals keep zero.\n\n- [ ] An explicit zero survives. (proof: property:props/total.sh)\n",
            ),
            (
                "plans/unwritten.md",
                "# Unwritten\n\nExit condition: totals keep zero.\n\n- [ ] An explicit zero survives. (proof: property:props/total.sh#never_written)\n",
            ),
            (
                "plans/vacuous.md",
                "# Vacuous\n\nExit condition: totals keep zero.\n\n- [ ] An explicit zero survives. (proof: property:props/vacuous.sh#zero_read_as_unset)\n",
            ),
            (
                "plans/proven.md",
                "# Proven\n\nExit condition: totals keep zero.\n\n- [ ] An explicit zero survives. (proof: property:props/total.sh#zero_read_as_unset)\n",
            ),
        ],
    },
    Fixture {
        rule: "L2.FACTORY_CONFIG_IS_LOCKED",
        policy_extra: "",
        extra_rules: "",
        files: &[(
            ".software-factory/locks/factory.lock.json",
            "{\n  \"schema_version\": 1,\n  \"files\": {\n    \".software-factory/policy.yaml\": \"0000000000000000000000000000000000000000000000000000000000000000\"\n  }\n}\n",
        )],
    },
    Fixture {
        rule: "L2.RUNNING_TOOLCHAIN_MATCHES_THE_PIN",
        // No Node release is 0.0.1, so the host either reports another
        // version or has no node at all, and both trip the rule. What each
        // format reads is proven with injected output in `PIN_CASES` below.
        policy_extra: "",
        extra_rules: "",
        files: &[(".node-version", "0.0.1\n")],
    },
    Fixture {
        rule: "L2.POLICY_ONLY_TIGHTENS",
        policy_extra: "        baseline: \"baseline\"\n",
        extra_rules: "  L3.GATE_HAS_FRESH_EVIDENCE:\n    enabled: true\n    options:\n      forbidden_in_goal: []\n      forbidden_actors: []\n",
        files: &[(
            "baseline/.software-factory/policy.yaml",
            "version: 1\nproject:\n  name: baseline\n  languages: [python]\nrules:\n  L2.POLICY_ONLY_TIGHTENS:\n    enabled: true\n  L3.GATE_HAS_FRESH_EVIDENCE:\n    enabled: true\n    options:\n      forbidden_in_goal: [/Users/]\n      forbidden_actors: [scripted]\n",
        )],
    },
    Fixture {
        rule: "L2.CATALOG_ONLY_TIGHTENS",
        policy_extra: "",
        extra_rules: "",
        // A fingerprint claiming `L1.COMPLEXITY_CEILING` was locked at 8.
        // This binary ships 12, so the pinned rule now permits four more paths
        // per function than the version agreed to — an upgrade nobody sees in
        // a diff.
        //
        // One dimension on purpose: `sf verify` proves only that a fixture
        // produces some finding, so carrying every dimension would let a
        // broken one hide behind a working one. The other nine are unit-tested
        // in `src/fingerprint.rs`.
        files: &[(
            ".software-factory/catalog.lock.json",
            "{\n  \"schema_version\": 1,\n  \"sf_version\": \"0.1.0\",\n  \"catalog_digest\": \"0000000000000000000000000000000000000000000000000000000000000000\",\n  \"rules\": {\n    \"L1.COMPLEXITY_CEILING\": {\n      \"severity\": \"medium\",\n      \"max\": 8\n    }\n  }\n}\n",
        )],
    },
    Fixture {
        rule: "L6.DEPENDENCY_VULNERABILITIES_ARE_SCANNED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.SECRETS_ARE_SCANNED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.WORKFLOWS_ARE_SCANNED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.INSECURE_PATTERNS_ARE_SCANNED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.DEAD_CODE_IS_DETECTED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.DATA_RACES_ARE_DETECTED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.PERFORMANCE_REGRESSION_IS_GUARDED",
        policy_extra: "",
        extra_rules: "",
        files: &[(".github/workflows/ci.yml", CI_WITHOUT_HAZARD_TOOLS)],
    },
    Fixture {
        rule: "L6.CI_JOBS_STAY_WITHIN_TIME_BUDGET",
        policy_extra: "      ci_budgets:\n        e2e:\n          max_p50_seconds: 900\n",
        extra_rules: "",
        files: &[(
            ".software-factory/ci-timings.json",
            "{\n  \"schema_version\": 1,\n  \"jobs\": {\n    \"e2e\": { \"p50_seconds\": 1100 }\n  }\n}\n",
        )],
    },
    Fixture {
        rule: "L6.URLS_ARE_DECODED_BY_THE_PLATFORM",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/loader.js",
                "// The three ways a hand decode goes wrong, all on lines the platform's\n\
                 // decoder never appears on.\n\
                 const decoded = decodeURIComponent(spec) === \"file:\" ? decodeURIComponent(spec) : spec;\n\
                 const stripped = spec.replace(\"file://\", \"\");\n\
                 const sliced = spec.slice(\"file://\".length);\n\
                 // The accepted form beside them: the platform's own decoder.\n\
                 import { fileURLToPath } from \"node:url\";\n\
                 const entry = fileURLToPath(new URL(spec));\n",
            ),
            (
                "src/loader.go",
                "package loader\n\n\
                 // Stripping the scheme by hand: the host segment and the escapes\
                 \n// are both wrong on the machines the author never ran.\
                 \nfunc toPath(raw string) string {\
                 \n\treturn strings.Replace(raw, \"file://\", \"\", 1)\
                 \n}\
                 \n\
                 \n// The accepted form beside them: the platform's own decoder.\
                 \nfunc fromURL(raw string) (string, error) {\
                 \n\tu, err := url.Parse(raw)\
                 \n\tif err != nil {\
                 \n\t\treturn \"\", err\
                 \n\t}\
                 \n\treturn u.Path, nil\
                 \n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L6.HOME_VARIABLES_ARE_PLATFORM_DERIVED",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "tests/expand.spec.ts",
                "// The violation and the accepted form together: the literal assignment\
                 \n// moves nothing on Windows; the platform-derived one names its own.\
                 \nprocess.env.HOME = scratch;\
                 \nconst home = process.platform === \"win32\" ? \"USERPROFILE\" : \"HOME\";\
                 \nprocess.env[home] = scratch;\
                 \n// The accepted restore beside them: an assertion failure before the\
                 \n// finally still unsets the variable.\
                 \ntry {\
                 \n  process.env[home] = scratch;\
                 \n} finally {\
                 \n  process.env[home] = prev;\
                 \n}\n",
            ),
            (
                "tests/expand_test.go",
                "package expand\n\n\
                 import \"os\"\n\n\
                 func TestExpansion(t *testing.T) {\
                 \n\t// HOME by its literal name: a no-op the moment this runs on a\
                 \n\t// machine whose home variable is USERPROFILE.\
                 \n\tos.Setenv(\"HOME\", t.TempDir())\
                 \n\tt.Cleanup(func() { os.Unsetenv(\"HOME\") })\
                 \n\t// The accepted form beside them: the name derived from the platform.\
                 \n\tname := \"HOME\"\
                 \n\tif runtime.GOOS == \"windows\" {\
                 \n\t\tname = \"USERPROFILE\"\
                 \n\t}\
                 \n\tos.Setenv(name, t.TempDir())\
                 \n}\n",
            ),
        ],
    },
    Fixture {
        rule: "L6.NO_BLOCKING_CALL_WHILE_HOLDING_A_LOCK",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/cache.py",
                "def refresh(lock, url):\n    with lock:\n        # The network call runs with every other thread queued behind it.\n        payload = requests.get(url).json()\n        _CACHE.update(payload)\n",
            ),
            (
                "src/cache.go",
                "package cache\n\nfunc Refresh(mu *sync.Mutex) {\n\tmu.Lock()\n\tdefer mu.Unlock()\n\t// Every other goroutine queues behind this sleep.\n\ttime.Sleep(2 * time.Second)\n}\n",
            ),
            (
                "src/cache.rs",
                "pub async fn refresh(state: &Mutex<Cache>, url: &str) {\n    let mut guard = state.lock().expect(\"poisoned\");\n    // Awaiting while holding a synchronous guard: the continuation can be\n    // scheduled onto a thread that then blocks on this same lock.\n    let payload = fetch(url).await;\n    guard.insert(payload);\n}\n",
            ),
            (
                "src/cache.rb",
                "def refresh(lock, url)\n  lock.synchronize do\n    # Every other thread queues behind this network call.\n    payload = Net::HTTP.get(URI(url))\n    CACHE.update(payload)\n  end\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L6.ONE_LOCK_AT_A_TIME",
        policy_extra: "",
        extra_rules: "",
        files: &[
            (
                "src/transfer.py",
                "def transfer(source_lock, target_lock, amount):\n    with source_lock:\n        debit(amount)\n        with target_lock:\n            credit(amount)\n",
            ),
            (
                "src/transfer.go",
                "package bank\n\nfunc Transfer(from *Account, to *Account, amount int) {\n\tfrom.mu.Lock()\n\tdefer from.mu.Unlock()\n\tto.mu.Lock()\n\tdefer to.mu.Unlock()\n\tfrom.balance -= amount\n\tto.balance += amount\n}\n",
            ),
            (
                "src/transfer.rs",
                "pub fn transfer(from: &Mutex<Account>, to: &Mutex<Account>, amount: u64) {\n    let mut source = from.lock().expect(\"poisoned\");\n    let mut target = to.lock().expect(\"poisoned\");\n    source.balance -= amount;\n    target.balance += amount;\n}\n",
            ),
            (
                "src/transfer.rb",
                "def transfer(source_lock, target_lock, amount)\n  source_lock.synchronize do\n    debit(amount)\n    target_lock.synchronize do\n      credit(amount)\n    end\n  end\nend\n",
            ),
        ],
    },
    Fixture {
        rule: "L5.NO_INERT_RULE",
        policy_extra: "",
        // Nine ways to be inert: a lock over nothing; source rules scoped
        // where nothing matches; and a toolchain rule naming only `java`.
        // Its non-empty map names no declared language, the hole it closes.
        //
        // Two stale conditional instances, both L3 rules aimed at a gate with
        // no activation or plan, and a plan budget scoped to no plan join them.
        //
        // `@tailwind4` is the control: its `when` matches, so it must stay
        // out. Each of the nine passes every run and reads exactly like a
        // rule that is protecting you.
        extra_rules: "  L2.GENERATED_FILES_ARE_LOCKED:\n    enabled: true\n    options:\n      scope: []\n  L1.NO_BLANKET_SUPPRESSION@inert:\n    enabled: true\n    options:\n      scope: [\"nonexistent/**\"]\n  L1.COMPLEXITY_CEILING@inert:\n    enabled: true\n    options:\n      scope: [\"nonexistent/**\"]\n  L6.DATA_RACES_ARE_DETECTED@toolchain_gap:\n    enabled: true\n    options:\n      tools:\n        java: [\"error-prone\", \"jcstress\"]\n  L4.PLAN_PROOF_BUDGET@inert:\n    enabled: true\n    options:\n      scope: [\"nonexistent/**\"]\n  L1.NO_BLANKET_SUPPRESSION@tailwind3:\n    enabled: true\n    when:\n      dependency: tailwindcss\n      manifest: package.json\n      version: \"^3\"\n  L1.NO_BLANKET_SUPPRESSION@quickbooks:\n    enabled: true\n    when:\n      dependency: node-quickbooks\n      manifest: package.json\n      version: \"^2\"\n  L1.NO_BLANKET_SUPPRESSION@tailwind4:\n    enabled: true\n    when:\n      dependency: tailwindcss\n      manifest: package.json\n      version: \"^4\"\n  L3.GATE_HAS_FRESH_EVIDENCE:\n    enabled: true\n  L3.GATE_COVERS_THE_PLAN:\n    enabled: true\n",
        files: &[
            // The bare `# noqa` is what makes the conditional instances
            // legible in a report: `@tailwind4`, whose `when` the manifest
            // satisfies, finds it, and the two stale instances of the same
            // rule stay silent on the same line.
            (
                "src/app.py",
                "print('a repository with a lock that locks nothing')\nvalue = compute()  # noqa\n",
            ),
            (
                "package.json",
                "{\n  \"name\": \"mutation\",\n  \"dependencies\": {\n    \"tailwindcss\": \"^4.0.2\"\n  }\n}\n",
            ),
        ],
    },
];

/// A repo-local rule that reads perfectly well and tells you to run something
/// this binary has never had. Only the prose is wrong, which is what makes it
/// the mutation: nothing about the check it configures is broken.
const RULE_NAMING_A_DEAD_COMMAND: &str = "\
id: L4.LOCAL_RULE_WITH_A_DEAD_COMMAND\n\
layer: L4\n\
title: A local rule whose fix names a command that does not exist\n\
severity: low\n\
statement: Nothing in this fixture violates this rule; its prose is the mutation.\n\
why: A rule needs a reason, and this one exists to carry a dead command in its fix.\n\
fix: Regenerate the manifest with `sf evidence record`, then commit it.\n\
ratchet: allowlist\n\
check:\n  kind: text_pattern\n\
defaults:\n  \
scope: [\"src/**\"]\n  \
forbidden:\n    \
- regex: \"a shape this fixture never contains\"\n      \
message: \"Unreachable: this rule is here for its prose, not its pattern.\"\n";

/// Two promises and no proof behind either: the first names a gate this
/// policy does not declare, the second names nothing at all. The third is
/// fenced, so it is the page showing the form rather than promising anything,
/// and it must stay quiet or the rule cannot be documented anywhere it scans.
const A_PAGE_THAT_PROMISES: &str = "\
# What this does\n\n\
<!-- claim: IMPORT_50K_UNDER_60S proven-by: bulk-import -->\n\
Import fifty thousand rows in under a minute.\n\n\
<!-- claim: SEARCH_IS_INSTANT -->\n\
Search feels instant on the largest workspace anyone has.\n\n\
Mark a promise like this:\n\n\
```\n\
<!-- claim: SOME_ID proven-by: some-gate -->\n\
```\n";

/// A property that holds as the code is and is broken by the mutation it
/// names: `zero_read_as_unset` planted, it fails.
const A_PROPERTY_THAT_CAN_FAIL: &str = "\
# total() keeps an explicit zero, over every generated line list.\n\
case \"${SF_FALSIFIER:-}\" in\n\
  zero_read_as_unset) exit 1 ;;\n\
esac\n\
exit 0\n";

/// The same claim with a generator that never reaches the case: it names
/// `zero_read_as_unset` and passes whether or not it is planted.
const A_PROPERTY_THAT_CANNOT_FAIL: &str = "\
# total() keeps an explicit zero; zero_read_as_unset is never generated.\n\
exit 0\n";

/// A believable CI file that tests and lints and hunts none of the hazards.
const CI_WITHOUT_HAZARD_TOOLS: &str = "name: ci\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: pytest\n      - run: npm test\n      - run: go test ./...\n      - run: cargo test\n";

/// One runtime-pin declaration format, held to a mutation and a repair.
///
/// The runtime's answer is injected rather than read from the host, so both
/// halves are exact on any machine. `files` state the pin; `mutation` is what
/// the version commands print when the process disagrees, `repair` when it
/// agrees.
#[cfg(test)]
pub struct PinCase {
    pub format: &'static str,
    pub files: &'static [(&'static str, &'static str)],
    pub mutation: &'static [(&'static str, &'static str)],
    pub repair: &'static [(&'static str, &'static str)],
}

#[cfg(test)]
pub const PIN_CASES: &[PinCase] = &[
    PinCase {
        format: ".nvmrc",
        files: &[(".nvmrc", "20.11.1\n")],
        mutation: &[("node --version", "v18.19.0")],
        repair: &[("node --version", "v20.11.1")],
    },
    PinCase {
        format: ".node-version",
        files: &[(".node-version", "v20\n")],
        mutation: &[("node --version", "v22.1.0")],
        repair: &[("node --version", "v20.18.0")],
    },
    PinCase {
        format: ".python-version",
        files: &[(".python-version", "3.12.1\n")],
        mutation: &[("python --version", "Python 3.11.9")],
        repair: &[("python --version", "Python 3.12.1")],
    },
    PinCase {
        format: "rust-toolchain.toml",
        files: &[(
            "rust-toolchain.toml",
            "[toolchain]\nchannel = \"1.80.0\"\ncomponents = [\"clippy\"]\n",
        )],
        mutation: &[("rustc --version", "rustc 1.79.0 (129f3b996 2024-06-10)")],
        repair: &[("rustc --version", "rustc 1.80.0 (051478957 2024-07-21)")],
    },
    // Two runtimes, one right and one wrong: the right one must not hide the
    // other, which is the reason each line is its own pin.
    PinCase {
        format: ".tool-versions",
        files: &[(
            ".tool-versions",
            "nodejs 20.11.1\npython 3.12.1 3.11.9\nterraform 1.9.0\n",
        )],
        mutation: &[
            ("node --version", "v20.11.1"),
            ("python --version", "Python 3.11.9"),
        ],
        repair: &[
            ("node --version", "v20.11.1"),
            ("python --version", "Python 3.12.1"),
        ],
    },
    // A minimum, in Go's own semantics: a newer local toolchain is the repair.
    PinCase {
        format: "go.mod",
        files: &[(
            "go.mod",
            "module example.com/app\n\ngo 1.22\n\ntoolchain go1.22.3\n",
        )],
        mutation: &[("go version", "go version go1.22.1 linux/amd64")],
        repair: &[("go version", "go version go1.23.2 linux/amd64")],
    },
    PinCase {
        format: "package.json",
        files: &[(
            "package.json",
            "{\"name\": \"app\", \"engines\": {\"node\": \">=18 <21\"}}\n",
        )],
        mutation: &[("node --version", "v22.0.0")],
        repair: &[("node --version", "v20.11.1")],
    },
];

/// The mini-policy a fixture runs under: the target rule, plus whatever the
/// fixture needs to be a coherent repository.
pub fn fixture_policy(fixture: &Fixture) -> String {
    // The placement rule's fixture has to declare the queue it welds its gate
    // back into. The generated template's `docs:` block carries `scan:` for
    // every fixture, so the queue joins it there — a second `docs:` key in
    // one YAML document is malformed rather than a merge, which the first
    // verify run found the honest way.
    let plans_dir = match fixture.rule {
        "L3.GATE_PLAN_NOT_IN_THE_QUEUE" => "\n  plans_dir: plans",
        _ => "",
    };
    let gates = match fixture.rule {
        "L3.GATE_HAS_FRESH_EVIDENCE" => {
            "gates:\n  checkout:\n    activation: [\"src/checkout/**\"]\n    evidence: \"evidence/checkout.json\"\n"
        }
        // The gate names a plan but requires no assertion, and the plan has
        // only visible debt. This is the floor: either side alone would make
        // the gate look purposeful while requiring nothing of the run.
        "L3.GATE_COVERS_THE_PLAN" => {
            "gates:\n  checkout:\n    activation: [\"src/checkout/**\"]\n    evidence: \"evidence/checkout.json\"\n    plan: \"plans/rewrite-checkout.md\"\n    required_assertions: []\n"
        }
        // A gate that exists and can never fire. The map is not empty, so
        // neither L3 rule is inert for the trivial reason; the `activation`
        // list is, so no change can turn the gate on, and no `plan:` is named,
        // so `gate_coverage` skips it. Deliberately the harder shape of each,
        // for the same reason the `tools:` map above names only `java`: the
        // empty-map case is the one a naive check already catches.
        "L5.NO_INERT_RULE" => {
            "gates:\n  checkout:\n    activation: []\n    evidence: \"evidence/checkout.json\"\n"
        }
        // The weld itself: the gate's criteria document sits inside the
        // queue of undone work. Remove the arm and `sf verify` fails here
        // first.
        "L3.GATE_PLAN_NOT_IN_THE_QUEUE" => {
            "gates:\n  checkout:\n    activation: [\"src/checkout/**\"]\n    evidence: \"evidence/checkout.json\"\n    plan: \"plans/rewrite-checkout.md\"\n    required_assertions: []\n"
        }
        _ => "gates: {}\n",
    };
    let extra_rule = fixture.extra_rules;
    format!(
        "# Generated mutation fixture for {rule}. It is supposed to fail.\n\
         version: 1\n\
         project:\n  \
           name: mutation-{rule}\n  \
           languages: [python, typescript, go, rust, ruby]\n\
         docs:\n  \
           scan: [\"docs/**/*.md\"]{plans_dir}\n\
         {gates}\
         rules:\n\
         {extra_rule}\
         \x20 {rule}:\n    enabled: true\n{options}",
        rule = fixture.rule,
        plans_dir = plans_dir,
        options = if fixture.policy_extra.is_empty() {
            String::new()
        } else {
            format!("    options:\n{}", fixture.policy_extra)
        }
    )
}

/// The policy a template-generated rule's fixture runs under.
pub fn minimal_policy(rule_id: &str) -> String {
    format!(
        "# Generated mutation fixture for {rule_id}. It is supposed to fail.\n\
         version: 1\n\
         project:\n  name: mutation\n  languages: [python, typescript, go, rust]\n\
         rules:\n  {rule_id}:\n    enabled: true\n"
    )
}

pub fn for_rule(rule: &str) -> Option<&'static Fixture> {
    FIXTURES.iter().find(|f| f.rule == rule)
}

#[cfg(test)]
mod runtime_pins {
    use super::PIN_CASES;
    use crate::catalog::Catalog;
    use crate::checks::runtime_pin::{Answers, READERS, check, scratch};

    fn rule() -> crate::catalog::Rule {
        Catalog::builtin()
            .expect("the built-in catalog loads")
            .get("L2.RUNNING_TOOLCHAIN_MATCHES_THE_PIN")
            .expect("the rule ships")
            .clone()
    }

    #[test]
    fn every_supported_format_has_a_case() {
        for (format, _) in READERS {
            assert!(
                PIN_CASES.iter().any(|case| case.format == *format),
                "{format} is read by the check and proven by nothing"
            );
        }
    }

    #[test]
    fn every_mutation_trips_the_rule_and_every_repair_clears_it() {
        for case in PIN_CASES {
            let root = scratch("case", case.files);
            let mutated = check(&rule(), &root, &Answers::printing(case.mutation));
            assert!(
                !mutated.is_empty(),
                "{}: the mutation did not trip the rule",
                case.format
            );
            let repaired = check(&rule(), &root, &Answers::printing(case.repair));
            assert!(
                repaired.is_empty(),
                "{}: the repair left {repaired:?}",
                case.format
            );
        }
    }

    /// Only the wrong line of a multi-runtime file is reported.
    #[test]
    fn one_matching_runtime_does_not_hide_another() {
        let case = PIN_CASES
            .iter()
            .find(|case| case.format == ".tool-versions")
            .expect("the case exists");
        let found = check(
            &rule(),
            &scratch("tools", case.files),
            &Answers::printing(case.mutation),
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].key, ".tool-versions:python");
    }
}

#[cfg(test)]
mod property_fixture {
    use super::{A_PROPERTY_THAT_CAN_FAIL, fixture_policy, for_rule};
    use crate::catalog::Catalog;
    use crate::checks::{Ctx, run_one};
    use crate::policy::{POLICY_PATH, Policy};
    use crate::ratchet::Ratchet;
    use std::path::Path;

    const RULE: &str = "L5.EVERY_PROPERTY_HAS_A_FALSIFIER";

    /// The fixture written out the way `sf fixtures` writes it.
    fn written() -> std::path::PathBuf {
        let fixture = for_rule(RULE).expect("the rule has a fixture");
        let policy = fixture_policy(fixture);
        let mut files: Vec<(&str, &str)> = fixture.files.to_vec();
        files.push((POLICY_PATH, policy.as_str()));
        crate::checks::runtime_pin::scratch("property-fixture", &files)
    }

    /// Each finding as `plan: kind`, sorted.
    fn findings(root: &Path, allow_commands: bool) -> Vec<String> {
        let policy = Policy::load(root).expect("the fixture policy loads");
        let catalog = Catalog::builtin().expect("the shipped catalog loads");
        let files = crate::scan::walk(root, &policy).expect("the fixture walks");
        let ratchet = Ratchet::default();
        let ctx = Ctx {
            root,
            policy: &policy,
            catalog: &catalog,
            files: &files,
            ratchet: &ratchet,
            changed: None,
            base: None,
            today: "2026-01-01".to_string(),
            allow_commands,
            overlay: None,
        };
        let rule = catalog.get(RULE).expect("the rule ships");
        let mut found: Vec<String> = run_one(rule, &ctx)
            .expect("the rule runs")
            .into_iter()
            .map(|f| {
                let plan = f.location.split(':').next().unwrap_or_default().to_string();
                let kind = f.key.split(':').next().unwrap_or_default().to_string();
                format!("{plan}: {kind}")
            })
            .collect();
        found.sort();
        found
    }

    /// The mutation trips the rule plan by plan, for exactly its own reason,
    /// and the control stays quiet once commands run. Without them, the two
    /// refusals that need nothing run still fire, so `sf verify` proves the
    /// rule either way.
    #[test]
    fn the_fixture_trips_each_refusal_and_the_repair_clears_it() {
        let root = written();
        assert_eq!(
            findings(&root, true),
            vec![
                "plans/unnamed.md: no-falsifier",
                "plans/unwritten.md: missing-falsifier",
                "plans/vacuous.md: unfalsified",
            ]
        );
        assert_eq!(
            findings(&root, false),
            vec![
                "plans/proven.md: not-run",
                "plans/unnamed.md: no-falsifier",
                "plans/unwritten.md: missing-falsifier",
                "plans/vacuous.md: not-run",
            ]
        );

        // The repair: each plan names a falsifier the property plants, and
        // the vacuous generator reaches its case.
        let cite = "property:props/total.sh#zero_read_as_unset";
        for (plan, broken) in [
            ("plans/unnamed.md", "property:props/total.sh)"),
            (
                "plans/unwritten.md",
                "property:props/total.sh#never_written)",
            ),
        ] {
            let path = root.join(plan);
            let text = std::fs::read_to_string(&path).expect("the plan reads");
            std::fs::write(&path, text.replace(broken, &format!("{cite})")))
                .expect("the plan is repaired");
        }
        std::fs::write(root.join("props/vacuous.sh"), A_PROPERTY_THAT_CAN_FAIL)
            .expect("the property is repaired");
        assert_eq!(findings(&root, true), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&root);
    }
}
