Slyy Writer for Windows

Markdown with a branded preview and PDF export, as Slyy Writer on macOS.
One program, Writer.exe, for Windows 10 (version 1607 or later) and
Windows 11 on x64. It needs no installer and nothing else.


Install

1. Unpack this folder where your programs live, for example
   %LOCALAPPDATA%\Programs\Slyy Writer
2. Start Writer.exe. Pin it to Start or the taskbar to find it again.
3. To open .md files with it: Settings (Ctrl+,), General,
   "Open .md Files with Slyy Writer", then choose it in the Windows
   page that opens.

Keep the Fonts folder next to Writer.exe: the page uses Hanken Grotesk
and Martian Mono from it. Without it, the page uses Segoe UI and Consolas.


What Writer keeps

%APPDATA%\Slyy Writer\brands.json      your brands
%APPDATA%\Slyy Writer\Fonts            fonts of your own, if you add any
%LOCALAPPDATA%\Slyy Writer\Recovery    copies of unsaved text, removed
                                       when you save or close
HKEY_CURRENT_USER\Software\Slyy\Writer the default brand

PDFs go to your Downloads folder.


Uninstall

1. Close Writer and delete its folder.
2. If you no longer want your brands, delete %APPDATA%\Slyy Writer
   and %LOCALAPPDATA%\Slyy Writer.
3. In the Registry Editor, under HKEY_CURRENT_USER, delete the key
   Software\Slyy\Writer. If you used "Open .md Files with Slyy Writer",
   also delete the key Software\Classes\SlyyWriter.md, the value
   SlyyWriter.md in Software\Classes\.md\OpenWithProgids and in
   Software\Classes\.markdown\OpenWithProgids, and the value
   Slyy Writer in Software\RegisteredApplications.


Haven

Revise with Haven (Ctrl+Shift+H) needs Slyy Haven running on this
computer. Writer holds no AI keys and calls no AI service itself.
Writer works without Haven and without a network connection; only a
brand's website colours and a logo from the web need the network.


Licences

Slyy Writer: MIT License, see LICENSE.txt.
Hanken Grotesk and Martian Mono: SIL Open Font License 1.1, see the
OFL files in the Fonts folder.
