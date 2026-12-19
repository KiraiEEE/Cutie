; cutie setup — per-user, no admin rights.
;
; Build with `installer\build.ps1`: it compiles cutie, stages the files and
; passes the version in. Compiling this script by hand needs
;   ISCC /DAppVersion=x.y.z /DSrcDir=<folder with cutie.exe + cutie.ico> cutie.iss
;
; What it does:
;   - installs cutie.exe into %LOCALAPPDATA%\cutie (the same folder
;     `cutie.exe --install` uses, so an older manual install is upgraded)
;   - registers "Download with Cutie" in the Explorer context menu
;     (by running `cutie.exe --register-menu`)
;   - adds a Start-Menu shortcut and an entry in Settings > Apps
;   - installs whatever is missing of yt-dlp, ffmpeg and a JavaScript runtime
;     (Deno): through winget first, then by direct download into the app folder
;     for anything still missing (no winget, or winget failed)
;
; `setup.exe /directdeps=1` skips winget and downloads all three (for testing).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SrcDir
  #define SrcDir "..\dist\stage"
#endif

#define MenuText "Download with Cutie"
#define SilentArgs "--silent --accept-package-agreements --accept-source-agreements --disable-interactivity"

[Setup]
AppId={{8C1F3B52-6C2E-4D0B-9E7A-5A1C7F3E2B10}
AppName=cutie
AppVersion={#AppVersion}
AppVerName=cutie {#AppVersion}
AppPublisher=KiraiEEE
AppPublisherURL=https://github.com/KiraiEEE/Cutie
AppSupportURL=https://github.com/KiraiEEE/Cutie/issues
DefaultDirName={localappdata}\cutie
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=cutie-{#AppVersion}-setup
SetupIconFile={#SrcDir}\cutie.ico
UninstallDisplayIcon={app}\cutie.exe
UninstallDisplayName=cutie
Compression=lzma2/ultra64
LZMAUseSeparateProcess=yes
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes

[Tasks]
Name: deps; Description: "Install what cutie needs: {code:MissingList}"; Check: AnythingMissing

[Files]
Source: "{#SrcDir}\cutie.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\cutie.ico"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
; same path `cutie.exe --install` uses, so an old shortcut is replaced
Name: "{autoprograms}\cutie\cutie"; Filename: "{app}\cutie.exe"; IconFilename: "{app}\cutie.ico"; Comment: "Download the video link on the clipboard"
Name: "{autoprograms}\cutie\cutie settings"; Filename: "{app}\cutie.exe"; Parameters: "--settings"; IconFilename: "{app}\cutie.ico"

[UninstallDelete]
; folders an older `cutie.exe --install` created — Inno only removes the ones
; it made itself
Type: files; Name: "{app}\yt-dlp.exe"
Type: files; Name: "{app}\ffmpeg.exe"
Type: files; Name: "{app}\ffprobe.exe"
Type: files; Name: "{app}\deno.exe"
; the shared ffmpeg build comes with its libraries
Type: files; Name: "{app}\av*-*.dll"
Type: files; Name: "{app}\sw*-*.dll"
Type: files; Name: "{app}\postproc-*.dll"
Type: dirifempty; Name: "{autoprograms}\cutie"
Type: dirifempty; Name: "{app}"

[UninstallRun]
Filename: "{app}\cutie.exe"; Parameters: "--unregister-menu"; Flags: runhidden waituntilterminated; RunOnceId: "menu"

[Run]
; the app writes its own context menu, so there is one definition of it
Filename: "{app}\cutie.exe"; Parameters: "--register-menu"; StatusMsg: "Adding the right-click menu..."; Flags: runhidden waituntilterminated
Filename: "{app}\cutie.exe"; Parameters: "--settings"; Description: "Open cutie settings"; Flags: postinstall nowait skipifsilent unchecked

[Code]
var
  DownloadPage: TDownloadWizardPage;
  NeedYtdlpFlag, NeedFfmpegFlag, NeedJsFlag: Boolean;

function ExpandEnvironmentStrings(lpSrc: String; lpDst: String; nSize: DWORD): DWORD;
  external 'ExpandEnvironmentStringsW@kernel32.dll stdcall';

function ExpandEnv(const S: String): String;
var
  Buf: String;
  N: DWORD;
begin
  Result := S;
  if Pos('%', S) = 0 then
    Exit;
  SetLength(Buf, 32767);
  N := ExpandEnvironmentStrings(S, Buf, 32767);
  if (N > 0) and (N <= 32767) then
    Result := Copy(Buf, 1, N - 1);
end;

{ The folders cutie itself searches. The PATH is read from the registry too:
  the installer may have inherited a stale one from Explorer. }
function ToolDirs(): String;
var
  P: String;
begin
  Result := ExpandConstant('{localappdata}\cutie') + ';' + GetEnv('PATH');
  if RegQueryStringValue(HKCU, 'Environment', 'Path', P) then
    Result := Result + ';' + P;
  if RegQueryStringValue(HKLM, 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment', 'Path', P) then
    Result := Result + ';' + P;
  Result := Result
    + ';' + ExpandConstant('{localappdata}\Microsoft\WinGet\Links')
    + ';' + GetEnv('USERPROFILE') + '\scoop\shims'
    + ';' + ExpandConstant('{commonappdata}\chocolatey\bin')
    + ';' + ExpandConstant('{commonpf64}\nodejs');
  Result := ExpandEnv(Result);
end;

function HasTool(const Exe: String): Boolean;
var
  Dirs, D: String;
  I: Integer;
begin
  Result := False;
  Dirs := ToolDirs() + ';';
  while (not Result) and (Dirs <> '') do
  begin
    I := Pos(';', Dirs);
    D := Trim(RemoveQuotes(Copy(Dirs, 1, I - 1)));
    Delete(Dirs, 1, I);
    if D <> '' then
      Result := FileExists(AddBackslash(D) + Exe);
  end;
end;

function WingetPath(Param: String): String;
begin
  Result := ExpandConstant('{localappdata}\Microsoft\WindowsApps\winget.exe');
end;

function UseWinget(): Boolean;
begin
  Result := FileExists(WingetPath(''));
end;

{ /directdeps=1 }
function Direct(): Boolean;
begin
  Result := ExpandConstant('{param:directdeps|0}') = '1';
end;

function AnythingMissing(): Boolean;
begin
  Result := Direct() or NeedYtdlpFlag or NeedFfmpegFlag or NeedJsFlag;
end;

function MissingList(Param: String): String;
begin
  Result := '';
  if NeedYtdlpFlag then
    Result := Result + ', yt-dlp';
  if NeedFfmpegFlag then
    Result := Result + ', ffmpeg';
  if NeedJsFlag then
    Result := Result + ', Deno';
  Delete(Result, 1, 2);
end;

procedure InitializeWizard();
begin
  NeedYtdlpFlag := not HasTool('yt-dlp.exe');
  NeedFfmpegFlag := not HasTool('ffmpeg.exe');
  { yt-dlp needs a JavaScript runtime for YouTube; cutie passes node on when
    it finds it, yt-dlp picks up deno by itself }
  NeedJsFlag := not (HasTool('deno.exe') or HasTool('node.exe'));
  DownloadPage := CreateDownloadPage(SetupMessage(msgWizardPreparing),
    'Downloading what cutie needs...', nil);
end;

function Fetch(const Url, Name: String): Boolean;
begin
  Result := False;
  DownloadPage.Clear;
  DownloadPage.Add(Url, Name, '');
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
      Result := True;
    except
      Log('download of ' + Name + ' failed: ' + GetExceptionMessage);
    end;
  finally
    DownloadPage.Hide;
  end;
end;

procedure Winget(const Id, What: String);
var
  Code: Integer;
begin
  WizardForm.StatusLabel.Caption := 'Installing ' + What + ' with winget (this can take a minute)...';
  if not Exec(WingetPath(''), 'install --exact --id ' + Id + ' {#SilentArgs}', '', SW_HIDE, ewWaitUntilTerminated, Code)
    or (Code <> 0) then
    Log('winget ' + Id + ' failed, code ' + IntToStr(Code));
end;

{ tar.exe is part of Windows 10 and later }
procedure Unzip(const Name, Args: String);
var
  Code: Integer;
begin
  WizardForm.StatusLabel.Caption := 'Unpacking ' + Name + '...';
  if not Exec(ExpandConstant('{sys}\tar.exe'),
    '-xf "' + ExpandConstant('{tmp}\') + Name + '" -C "' + ExpandConstant('{app}') + '" ' + Args,
    '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    Log('unpacking ' + Name + ' failed, code ' + IntToStr(Code));
end;

procedure InstallDeps();
begin
  if UseWinget() and not Direct() then
  begin
    { yt-dlp's winget package pulls in ffmpeg and Deno as dependencies }
    if NeedYtdlpFlag then
      Winget('yt-dlp.yt-dlp', 'yt-dlp, ffmpeg and Deno')
    else
    begin
      if NeedFfmpegFlag then
        Winget('yt-dlp.FFmpeg', 'ffmpeg');
      if NeedJsFlag then
        Winget('DenoLand.Deno', 'Deno');
    end;
  end;

  { whatever is still missing goes next to cutie.exe, where it looks first }
  if Direct() or not HasTool('yt-dlp.exe') then
    if Fetch('https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe', 'yt-dlp.exe') then
      CopyFile(ExpandConstant('{tmp}\yt-dlp.exe'), ExpandConstant('{app}\yt-dlp.exe'), False);
  if Direct() or not HasTool('ffmpeg.exe') then
    if Fetch('https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl-shared.zip', 'ffmpeg.zip') then
      Unzip('ffmpeg.zip', '--strip-components=2 --exclude "*/ffplay.exe" "*/bin/*"');
  if Direct() or not (HasTool('deno.exe') or HasTool('node.exe')) then
    if Fetch('https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip', 'deno.zip') then
      Unzip('deno.zip', '');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('deps') then
    InstallDeps();
end;

procedure CurPageChanged(CurPageID: Integer);
var
  Msg, Still: String;
begin
  if CurPageID <> wpFinished then
    Exit;
  Msg := 'cutie is installed.' + #13#10#13#10 +
    'Copy a video link, then right-click inside any folder > {#MenuText} > Download.' + #13#10 +
    '(On Windows 11 it is under "Show more options".)';
  Still := '';
  if not HasTool('yt-dlp.exe') then
    Still := Still + ', yt-dlp';
  if not HasTool('ffmpeg.exe') then
    Still := Still + ', ffmpeg';
  if not (HasTool('deno.exe') or HasTool('node.exe')) then
    Still := Still + ', Deno';
  if Still <> '' then
  begin
    Delete(Still, 1, 2);
    Msg := Msg + #13#10#13#10 + 'Still missing: ' + Still + '. Check the internet connection and run this setup again.';
  end;
  WizardForm.FinishedLabel.Caption := Msg;
end;
