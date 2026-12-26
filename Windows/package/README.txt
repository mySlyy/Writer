Slyy Writer for Windows

Markdown with a branded preview and PDF export, as Slyy Writer on macOS.
One program, Writer.exe, for Windows 10 (version 1607 or later) and
Windows 11 on x64. It needs no installer. PDFs are made with the
"Microsoft Print to PDF" printer that comes with Windows; if it was
removed, turn it on again in "Turn Windows features on or off".


Install

1. Unpack the zip where your programs live, for example into
   %LOCALAPPDATA%\Programs, which gives %LOCALAPPDATA%\Programs\Slyy Writer.
2. Start Writer.exe. Pin it to Start or the taskbar to find it again.
3. To open .md files with it: Settings (Ctrl+,), General,
   "Open .md Files with Slyy Writer", then choose it in the Windows
   page that opens.

Keep the Fonts folder next to Writer.exe: the page uses Hanken Grotesk
and Martian Mono from it. Without it, the page uses Segoe UI and Consolas.


What Writer keeps

%APPDATA%\Slyy Writer\brands.json      your brands
%APPDATA%\Slyy Writer\Fonts            fonts of your own (.ttf, .otf), if
                                       you make the folder and add any
%LOCALAPPDATA%\Slyy Writer\Recovery    copies of unsaved text, removed
                                       when you save or close
HKEY_CURRENT_USER\Software\Slyy\Writer the default brand

PDFs go to your Downloads folder.


Update

Close Writer and replace the files in its folder with the new ones.
Your brands and the default brand stay where they are.


Uninstall

1. Close Writer and delete its folder.
2. Delete %LOCALAPPDATA%\Slyy Writer: after a crash it can still hold
   copies of unsaved text. If you no longer want your brands, delete
   %APPDATA%\Slyy Writer as well.
3. In the Registry Editor, under HKEY_CURRENT_USER, delete the key
   Software\Slyy\Writer, and Software\Slyy if nothing else is in it.
   If you used "Open .md Files with Slyy Writer", also delete the key
   Software\Classes\SlyyWriter.md, the value SlyyWriter.md in
   Software\Classes\.md\OpenWithProgids and in
   Software\Classes\.markdown\OpenWithProgids, and the value
   Slyy Writer in Software\RegisteredApplications. If Windows opened
   .md files with Slyy Writer by default, choose another app for them
   in Settings, Apps, Default apps.


Haven

Revise with Haven (Ctrl+Shift+H) needs Slyy Haven running on this
computer. Writer holds no AI keys and calls no AI service itself.
Writer works without Haven.


Network

Writer works without a network connection. It goes online only for:
- pictures that a document or a brand's logo names by a web address,
  loaded whenever the preview or a PDF is made, as a browser would.
  The site that serves a picture can see when it was loaded.
- Refresh Colours from Website in Settings, when you choose it.
- links you click, which open in your browser.
Plain http:// is used only for addresses on this computer. Writer sends
no usage data and does not check for updates.


Licences

Slyy Writer: MIT License, see LICENSE.txt.
Hanken Grotesk and Martian Mono: SIL Open Font License 1.1, see the
OFL files in the Fonts folder.
