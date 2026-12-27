# Create a fresh project with one command. Pass a different folder for a second copy.
param([string]$Folder = "feedback-course")
$ErrorActionPreference = "Stop"
$tool = Join-Path $PSScriptRoot "..\lessonforge.exe"
function Invoke-LessonForge {
    & $tool @args
    if ($LASTEXITCODE -ne 0) { throw "LessonForge could not complete the command." }
}

Invoke-LessonForge new $Folder --title "Giving useful feedback" --brand "Team Skills" --theme ocean --pass 80
Invoke-LessonForge -p $Folder import (Join-Path $PSScriptRoot "lesson.md")
Invoke-LessonForge -p $Folder reveal "Compare two comments" --item "Vague=This chart needs work." --item "Specific=The chart uses two different units. Could we use minutes for both columns?"
Invoke-LessonForge -p $Folder branch "Where would you like to practise?" --choice "In a meeting=meeting" --choice "In an email=email"
Invoke-LessonForge -p $Folder slide "In a meeting" --id meeting --body "Ask a question and pause so your teammate can respond." --next check
Invoke-LessonForge -p $Folder slide "In an email" --id email --body "Point to a particular chart or paragraph so the reader can find it quickly."
Invoke-LessonForge -p $Folder quiz "Which comment offers a clear next step?" --id check --option "The chart is confusing." --option "Could we use minutes for both columns?" --correct 2 --feedback "The second comment proposes a specific change."
Invoke-LessonForge -p $Folder check
Invoke-LessonForge -p $Folder build
Invoke-LessonForge -p $Folder build --format single
