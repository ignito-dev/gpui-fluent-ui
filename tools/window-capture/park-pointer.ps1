# Moves the pointer to the bottom-right corner of the primary screen, where it
# is over no window.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[System.Windows.Forms.Cursor]::Position =
    New-Object System.Drawing.Point(($bounds.Right - 1), ($bounds.Bottom - 1))
