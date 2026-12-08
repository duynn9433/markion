## ADDED Requirements

### Requirement: The interface SHALL be available in Vietnamese
The system SHALL offer Vietnamese (`Tiếng Việt`, persisted as `vi`) as a selectable interface language with the same message coverage and format placeholders as English.

#### Scenario: Common Vietnamese aliases are accepted
- **WHEN** the persisted language code is `vi`, `vi-vn`, `vie`, `vietnamese`, or `tiếng việt`
- **THEN** the system selects Vietnamese as the interface language

#### Scenario: Placeholders are preserved
- **WHEN** a parameterised message is shown in Vietnamese
- **THEN** it contains the same placeholders as the English message

#### Scenario: Examples gallery without translated examples
- **WHEN** the user opens Examples and Templates with Vietnamese selected
- **THEN** the system shows the English examples instead of a missing-resource error
