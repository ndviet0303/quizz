# Spec Delta

## Purpose

Gives the learner a quiet 25/5 focus timer in the toolbar that keeps running across pages and reloads without involving the backend.

## ADDED Requirements

### Requirement: 25/5 timer in the toolbar
The frontend SHALL show a ghost toolbar button labelled "Pomodoro" when idle and `mm:ss` while running, SHALL start a 25-minute focus phase on click, pause/resume on subsequent clicks, switch automatically to a 5-minute break and back to idle, and SHALL persist phase and end time in `localStorage` so a reload continues the countdown.

#### Scenario: Start focus
- **WHEN** the user clicks "Pomodoro"
- **THEN** the button shows "25:00" counting down and a secondary "Đặt lại" action appears

#### Scenario: Focus ends
- **WHEN** the focus countdown reaches 00:00
- **THEN** the timer switches to a 5-minute break showing "Nghỉ 05:00" and the tab title gets the prefix "(Nghỉ) "

#### Scenario: Survives reload
- **WHEN** the user reloads the page 3 minutes into a focus phase
- **THEN** the button shows about 22:00 and keeps counting

#### Scenario: Reset
- **WHEN** the user clicks "Đặt lại"
- **THEN** the timer returns to the idle label "Pomodoro" and `localStorage` no longer holds a running phase
