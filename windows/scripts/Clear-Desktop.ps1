# Closes the last page of the setup of Windows 11, which GitHub's machines still show, and the start menu that comes after it.
Get-Process | Where-Object ProcessName -Match 'WWAHost|CloudExperienceHost' | Stop-Process -Force
Start-Sleep 5
(New-Object -ComObject WScript.Shell).SendKeys('{ESC}')
