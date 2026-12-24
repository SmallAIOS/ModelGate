# Spec Delta

## MODIFIED Requirements

### Requirement: npm advisory posture

The repository SHALL keep Dependabot alerts and Dependabot security updates enabled for the npm ecosystem. CI SHALL run an npm advisory check against the committed `ui/modelgate-web/package-lock.json` on every pull request and on every push to `main` or `develop`, and the CI Gate SHALL depend on it so that an unaddressed high or critical advisory blocks merging.

#### Scenario: No open critical or high alerts after this change

- **WHEN** a dependency change lands on `develop`
- **THEN** `ui/modelgate-web/package-lock.json` MUST NOT resolve any package to a version with a known high or critical advisory
- **AND** the corresponding Dependabot alerts MUST close on the next scan

#### Scenario: High or critical npm advisory blocks the gate

- **WHEN** a pull request's locked npm dependencies match an advisory of high or critical severity
- **THEN** the job running the npm advisory check MUST fail
- **AND** the pull request MUST NOT pass the CI Gate

#### Scenario: Lower-severity npm advisory does not block

- **WHEN** the only matching npm advisories are of low or moderate severity
- **THEN** the npm advisory check MUST pass
- **AND** the advisories MUST appear in the job log

#### Scenario: Future npm advisory arrives as a fix PR

- **WHEN** a new advisory is published against a locked npm dependency
- **THEN** Dependabot MUST be able to open an automated security-update pull request (the feature is enabled at the repo level)

#### Scenario: Dependabot alerts are verifiable

- **WHEN** an operator runs `gh api repos/SmallAIOS/ModelGate/dependabot/alerts`
- **THEN** the API MUST return a list of alerts rather than reporting that alerts are disabled
