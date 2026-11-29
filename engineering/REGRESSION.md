# Regression and independent review

The [requirement matrix](../docs/REQUIREMENTS_MATRIX.md) inventories accepted behavior, implementation, current evidence and gaps. The [behavior contracts](behaviors.json) bind product groups to those permanent identifiers, supported platforms, executable checks and outstanding acceptance. Hosted results never supply physical output, operator use or production secure-baking approval.

Required evidence identifies the source, verification revision, lane, runtime and completed checks. A run with a missing check, duplicate result, skipped required check or different source cannot satisfy a lane. Contract or baseline changes require separate independent review. Use the current approved Git revision to read policies and run verification against candidate Git objects as data.

[CODEOWNERS](../.github/CODEOWNERS) requests review for policy, controlled verification and release paths. Requests for review are only an advisory control until GitHub branch rules are enabled. Keep the existing independent integration and release authority until the trusted check is deployed and required checks are verified against the release path.

A valid corrective change retains the original passing expectations, adds the reproducer and runs the applicable downstream suites. Deliberate failures belong in disposable worktrees or existing fixtures.

On GitHub, the trusted policy workflow reads source and review metadata using the
base revision. It fetches candidate Git objects without checking them out or
executing them. It attaches its result to the specific head commit. Re-run the
trusted workflow after a separate protected review so it reads the current
approval for that exact commit. An author cannot approve their own protected
change.

Branch protection must be installed explicitly after the workflow lands and
demonstrates a trusted result. Before enabling required checks, verify that
the registered release authority can still make its approved versioned push.
A repository owner checks the workflow provenance and exact receipts during
bootstrap. A source-policy result alone cannot complete device or release
qualification.
