tell application "Finder"
    with timeout of 50 seconds
        tell disk "Blot"
            open
            tell container window
                set current view to icon view
                set toolbar visible to false
                set statusbar visible to false
                set bounds to {240, 140, 880, 648}
            end tell
            tell icon view options of container window
                set arrangement to not arranged
                set icon size to 112
                set text size to 13
                set background picture to file ".background:back.png"
            end tell
            set position of item "Blot.app" to {170, 170}
            set position of item "Applications" to {470, 170}
            set position of item "If macOS stops Blot.txt" to {548, 392}
            update without registering applications
            delay 2
            close
        end tell
    end timeout
end tell
