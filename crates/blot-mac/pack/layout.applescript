tell application "Finder"
    with timeout of 50 seconds
        tell disk "Blot"
            open
            tell container window
                set current view to icon view
                set toolbar visible to false
                set statusbar visible to false
                set bounds to {240, 140, 880, 652}
            end tell
            set look to icon view options of container window
            set arrangement of look to not arranged
            set icon size of look to 112
            set text size of look to 13
            set background picture of look to file ".background:back.png"
            set position of item "Blot.app" to {170, 170}
            set position of item "Applications" to {470, 170}
            set position of item "If macOS stops Blot.txt" to {540, 346}
            update without registering applications
            delay 2
            close
        end tell
    end timeout
end tell
