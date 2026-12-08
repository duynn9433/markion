## ADDED Requirements

### Requirement: The interface font SHALL be configurable
The system SHALL let the user choose an installed font family for menus, sidebars, outline and dialogs, independently of document fonts, and persist the choice.

#### Scenario: No explicit choice
- **WHEN** `interface_font_family` is absent
- **THEN** the interface uses the platform default font

#### Scenario: Explicit choice
- **WHEN** the user selects a family in Preferences
- **THEN** the interface is redrawn in that family and the choice survives a restart
