// ページの文言。アプリが対応している 9 言語 (日本語・英語・簡体字中国語・繁体字中国語・韓国語・ドイツ語・フランス語・イタリア語・スペイン語)。
// 数値はすべて、アプリで実測した値か、ソースにある定義から取ったもの。
export const LANGS = ["ja", "en", "zh", "tw", "ko", "de", "fr", "it", "es"] as const;
export type Lang = (typeof LANGS)[number];

/** 言語の切り替えに出す名前 (その言語自身での表記) */
export const NATIVE: Record<Lang, string> = { ja: "日本語", en: "English", zh: "简体中文", tw: "繁體中文", ko: "한국어", de: "Deutsch", fr: "Français", it: "Italiano", es: "Español" };

/** ページの場所。日本語が基準で、ほかは /<コード>/ */
export const pathFor = (l: Lang) => (l === "ja" ? "/" : `/${l}/`);

export interface Copy {
  title: string;
  description: string;
  nav: { features: string; light: string; needs: string; download: string; language: string; skip: string; onPage: string };
  hero: { title: string; kind: string; lead: string; primary: string; platform: string; secondary: string; shotAlt: string };
  needs: { title: string; artAlt: string; lead: string; rows: [string, string][] };
  features: { title: string; panels: { id: string; title: string; body: string; alt: string }[] };
  light: { title: string; rows: [string, string][]; note: string };
  more: { title: string; shotAlt: string; rows: [string, string][] };
  close: { title: string; lead: string; button: string; version: string; pending: string; smartscreen: string; shotAlt: string };
  archive: { link: string; title: string; lead: string; latest: string; download: string; changes: string; size: string; back: string; notes: Record<string, string[]> };
  footer: { text: string; mascotAlt: string };
}

const FOOT = "© 2026 mashiro3. All rights reserved.";

export const copy: Record<Lang, Copy> = {
  ja: {
    title: "kawaiiplayer2 | かわいくて、軽い音楽・動画プレイヤー",
    description: "音楽も動画もチャンネルも、ひとつのウィンドウで。Windows 用の、かわいくて軽いプレイヤー。",
    nav: { features: "機能", light: "軽さ", needs: "動作環境", download: "ダウンロード", language: "言語", skip: "本文へ移動", onPage: "ページ内" },
    hero: {
      title: "かわいくて、|軽い。",
      kind: "音楽・動画プレイヤー",
      lead: "音楽も動画もチャンネルも、ひとつのウィンドウで。Windows 用のプレイヤーです。",
      primary: "ダウンロード",
      platform: "Windows 10 / 11 (64ビット)",
      secondary: "機能を見る",
      shotAlt: "ダークテーマの kawaiiplayer2。曲の一覧と、再生中の曲を示す下のバー。",
    },
    needs: {
      title: "動作環境",
      artAlt: "インストーラーの横に出る画像",
      lead: "入れるのに、特別なものは要りません。",
      rows: [
        ["対応 OS", "Windows 10 / 11 (64ビット)"],
        ["インストーラー", "約 96MB"],
        ["対応ファイル", "音楽 12 種類、動画 13 種類の拡張子"],
        ["表示言語", "日本語、英語、中国語 (簡体字・繁体字)、韓国語、ドイツ語、フランス語、イタリア語、スペイン語"],
        ["アンインストール", "設定とライブラリを残すか消すか、選べます"],
      ],
    },
    features: {
      title: "ひとつずつ、見てみる。",
      panels: [
        { id: "albums", title: "アルバムで選ぶ", body: "フォルダを選ぶだけで、ジャケット付きのライブラリができます。アーティストごとにまとまり、アルバムがばらけません。", alt: "ジャケットが並ぶアルバムの画面" },
        { id: "sound", title: "音を整える", body: "10 バンドのイコライザーとコンプレッサー。曲のつなぎは、ギャップレスかクロスフェードを選べます。", alt: "10 バンドのイコライザーの画面" },
        { id: "theme", title: "色を選ぶ", body: "ライトとダーク、アクセントの色を切り替えられます。自分のテーマも、JSON で作れます。", alt: "テーマの設定画面" },
        { id: "language", title: "言葉を選ぶ", body: "表示は 9 つの言語。設定で選ぶと、すぐに切り替わります。", alt: "日本語表示の kawaiiplayer2" },
      ],
    },
    light: {
      title: "軽さは、数字で。",
      rows: [
        ["ウィンドウが出るまで", "約 0.5 秒"],
        ["待機中のメモリ", "約 110 MB"],
        ["待機中の CPU", "1% 未満"],
        ["音楽の再生中の CPU", "2〜3%"],
      ],
      note: "筆者の PC (Windows 11) で、リリースビルドを測った値です。CPU は 1 コアを 100% とした割合で、環境によって変わります。",
    },
    more: {
      title: "ほかにも",
      shotAlt: "ミニウィンドウ。ジャケットと曲名、操作ボタンだけの小さな枠なしウィンドウ。",
      rows: [
        ["動画", "字幕と音声トラックの切り替え、シークバーのプレビュー、HDR の検出。"],
        ["チャンネル", "M3U を追加すると、テレビやラジオの配信を一覧から再生できます。"],
        ["ミニウィンドウ", "常に手前に出る、枠のない小さなウィンドウ。"],
        ["ロック画面とメディアキー", "曲名とジャケットを表示し、キーボードやヘッドホンで操作できます。"],
        ["Discord", "再生中の曲をプロフィールに出せます。オフにもできます。"],
        ["既定のアプリ", "音楽や動画のファイルを、ダブルクリックで開けます。"],
      ],
    },
    close: {
      title: "ダウンロード",
      lead: "Windows 10 / 11 用。",
      button: "Windows 版をダウンロード",
      version: "バージョン",
      pending: "配布ページは準備中です。",
      smartscreen: "署名をしていないため、初回の起動で Windows の SmartScreen が警告を出すことがあります。",
      shotAlt: "再生中の画面。ジャケットと曲名が大きく出ています。",
    },
    archive: {
      link: "過去のバージョン",
      title: "アーカイブ",
      lead: "kawaiiplayer2 のこれまでの版です。",
      latest: "最新",
      download: "ダウンロード",
      changes: "変更点",
      size: "サイズ",
      back: "← トップへ戻る",
      notes: { "0.2.1": ["アイコンを新しくしました。"], "0.2.0": ["インストーラーを改修しました。", "表示言語に繁体字中国語 (繁體中文) を追加しました。"], "0.1.0": ["初回公開。"] },
    },
    footer: { text: FOOT, mascotAlt: "kawaiiplayer2 のキャラクター" },
  },

  en: {
    title: "kawaiiplayer2 | a cute, light music and video player",
    description: "Music, video and channels in one window. A cute and light player for Windows.",
    nav: { features: "features", light: "light", needs: "requirements", download: "download", language: "language", skip: "skip to content", onPage: "on this page" },
    hero: {
      title: "cute,|and light.",
      kind: "music and video player",
      lead: "Music, video and channels in one window. A player for Windows.",
      primary: "download",
      platform: "Windows 10 / 11 (64-bit)",
      secondary: "see the features",
      shotAlt: "kawaiiplayer2 in the dark theme: a track list and the bar showing the song now playing.",
    },
    needs: {
      title: "requirements",
      artAlt: "The image beside the installer's steps",
      lead: "Nothing special to install it.",
      rows: [
        ["system", "Windows 10 / 11 (64-bit)"],
        ["installer", "About 96 MB"],
        ["file types", "12 music and 13 video extensions"],
        ["languages", "English, Japanese, Chinese (Simplified and Traditional), Korean, German, French, Italian and Spanish"],
        ["uninstall", "You choose whether to keep your settings and library"],
      ],
    },
    features: {
      title: "take a look.",
      panels: [
        { id: "albums", title: "pick by album", body: "Choose a folder and your library appears with its covers. Tracks gather under each artist, so albums stay together.", alt: "The albums screen with covers in a grid" },
        { id: "sound", title: "shape the sound", body: "A 10-band equalizer and a compressor. Between tracks, choose gapless playback or a crossfade.", alt: "The 10-band equalizer screen" },
        { id: "theme", title: "pick a colour", body: "Switch between light and dark and choose an accent colour. You can write your own theme in JSON.", alt: "The theme settings screen" },
        { id: "language", title: "pick a language", body: "Nine display languages. Choose one in the settings and it changes at once.", alt: "kawaiiplayer2 shown in Japanese" },
      ],
    },
    light: {
      title: "light, in numbers.",
      rows: [
        ["until the window appears", "about 0.5 s"],
        ["memory when idle", "about 110 MB"],
        ["CPU when idle", "under 1%"],
        ["CPU playing music", "2 to 3%"],
      ],
      note: "Measured by the author on a Windows 11 PC with the release build. CPU is a share of one core and will vary on your machine.",
    },
    more: {
      title: "and more.",
      shotAlt: "The mini window: a small frameless player with the cover, the title and the controls.",
      rows: [
        ["video", "Subtitle and audio track switching, seek-bar previews and HDR detection."],
        ["channels", "Add an M3U file and play TV and radio streams from a list."],
        ["mini window", "A small frameless window that stays on top."],
        ["lock screen and media keys", "Shows the title and cover. Keyboard and headphone keys work."],
        ["Discord", "Show what is playing on your profile, or turn it off."],
        ["default app", "Open music and video files with a double-click."],
      ],
    },
    close: {
      title: "download",
      lead: "For Windows 10 / 11.",
      button: "Download for Windows",
      version: "version",
      pending: "The download page is not ready yet.",
      smartscreen: "The installer is not code-signed, so Windows SmartScreen may warn you the first time you run it.",
      shotAlt: "The now-playing screen with the cover and the title shown large.",
    },
    archive: {
      link: "Past versions",
      title: "Archive",
      lead: "Every version of kawaiiplayer2 released so far.",
      latest: "Latest",
      download: "Download",
      changes: "Changes",
      size: "Size",
      back: "← Back to the top page",
      notes: { "0.2.1": ["Refreshed the app icon."], "0.2.0": ["Reworked the installer.", "Added Traditional Chinese (繁體中文) as a display language."], "0.1.0": ["First release."] },
    },
    footer: { text: FOOT, mascotAlt: "The kawaiiplayer2 character" },
  },

  zh: {
    title: "kawaiiplayer2 | 可爱又轻巧的音乐与视频播放器",
    description: "音乐、视频和频道,尽在一个窗口。一款可爱又轻巧的 Windows 播放器。",
    nav: { features: "功能", light: "轻巧", needs: "运行环境", download: "下载", language: "语言", skip: "跳到正文", onPage: "本页导航" },
    hero: {
      title: "可爱,|而且轻。",
      kind: "音乐与视频播放器",
      lead: "音乐、视频和频道,尽在一个窗口。一款适用于 Windows 的播放器。",
      primary: "下载",
      platform: "Windows 10 / 11 (64 位)",
      secondary: "查看功能",
      shotAlt: "深色主题的 kawaiiplayer2:歌曲列表,以及显示正在播放歌曲的底栏。",
    },
    needs: {
      title: "运行环境",
      artAlt: "安装程序旁边显示的图片",
      lead: "安装不需要任何特别的东西。",
      rows: [
        ["系统", "Windows 10 / 11 (64 位)"],
        ["安装程序", "约 96 MB"],
        ["支持的文件", "12 种音乐扩展名,13 种视频扩展名"],
        ["显示语言", "日语、英语、简体中文、繁体中文、韩语、德语、法语、意大利语和西班牙语"],
        ["卸载", "可选择保留或删除设置和曲库"],
      ],
    },
    features: {
      title: "逐一看看。",
      panels: [
        { id: "albums", title: "按专辑挑选", body: "选好文件夹,就会生成带封面的曲库。歌曲按艺术家归类,专辑不会被拆散。", alt: "封面排成网格的专辑界面" },
        { id: "sound", title: "调整音质", body: "10 段均衡器和压缩器。歌曲之间可选择无缝播放或淡入淡出。", alt: "10 段均衡器界面" },
        { id: "theme", title: "挑选颜色", body: "可切换浅色与深色,并选择强调色。也可以用 JSON 制作自己的主题。", alt: "主题设置界面" },
        { id: "language", title: "选择语言", body: "支持 9 种显示语言。在设置中选择后立即生效。", alt: "日语界面的 kawaiiplayer2" },
      ],
    },
    light: {
      title: "轻巧,看数字。",
      rows: [
        ["窗口出现用时", "约 0.5 秒"],
        ["待机时的内存", "约 110 MB"],
        ["待机时的 CPU", "低于 1%"],
        ["播放音乐时的 CPU", "2% 至 3%"],
      ],
      note: "由作者在 Windows 11 电脑上测量发布版得出。CPU 以单个核心为 100% 计算,会因电脑而异。",
    },
    more: {
      title: "还有更多。",
      shotAlt: "迷你窗口:只有封面、曲名和控制按钮的无边框小窗口。",
      rows: [
        ["视频", "切换字幕和音轨、进度条预览、HDR 检测。"],
        ["频道", "添加 M3U 文件后,即可从列表播放电视和广播流。"],
        ["迷你窗口", "始终置顶的无边框小窗口。"],
        ["锁屏与媒体键", "显示曲名和封面,键盘和耳机按键均可控制。"],
        ["Discord", "可在个人资料中显示正在播放的歌曲,也可以关闭。"],
        ["默认应用", "双击音乐和视频文件即可打开。"],
      ],
    },
    close: {
      title: "下载",
      lead: "适用于 Windows 10 / 11。",
      button: "下载 Windows 版",
      version: "版本",
      pending: "下载页面正在准备中。",
      smartscreen: "安装程序未经代码签名,首次运行时 Windows SmartScreen 可能会发出警告。",
      shotAlt: "正在播放的界面,封面和曲名显示得很大。",
    },
    archive: {
      link: "历史版本",
      title: "存档",
      lead: "kawaiiplayer2 迄今发布的所有版本。",
      latest: "最新",
      download: "下载",
      changes: "更新内容",
      size: "大小",
      back: "← 返回首页",
      notes: { "0.2.1": ["更新了应用图标。"], "0.2.0": ["改进了安装程序。", "新增繁体中文 (繁體中文) 显示语言。"], "0.1.0": ["首次发布。"] },
    },
    footer: { text: FOOT, mascotAlt: "kawaiiplayer2 的角色" },
  },

  tw: {
    title: "kawaiiplayer2 | 可愛又輕巧的音樂與影片播放器",
    description: "音樂、影片和頻道，盡在一個視窗。一款可愛又輕巧的 Windows 播放器。",
    nav: { features: "功能", light: "輕巧", needs: "執行環境", download: "下載", language: "語言", skip: "跳到內文", onPage: "本頁導覽" },
    hero: {
      title: "可愛，|而且輕。",
      kind: "音樂與影片播放器",
      lead: "音樂、影片和頻道，盡在一個視窗。一款適用於 Windows 的播放器。",
      primary: "下載",
      platform: "Windows 10 / 11 (64 位元)",
      secondary: "查看功能",
      shotAlt: "深色佈景主題的 kawaiiplayer2：歌曲清單，以及顯示正在播放歌曲的底列。",
    },
    needs: {
      title: "執行環境",
      artAlt: "安裝程式旁邊顯示的圖片",
      lead: "安裝不需要任何特別的東西。",
      rows: [
        ["系統", "Windows 10 / 11 (64 位元)"],
        ["安裝程式", "約 96 MB"],
        ["支援的檔案", "12 種音樂副檔名，13 種影片副檔名"],
        ["顯示語言", "日文、英文、簡體中文、繁體中文、韓文、德文、法文、義大利文和西班牙文"],
        ["解除安裝", "可選擇保留或刪除設定和音樂庫"],
      ],
    },
    features: {
      title: "逐一看看。",
      panels: [
        { id: "albums", title: "依專輯挑選", body: "選好資料夾，就會產生帶封面的音樂庫。歌曲依演出者歸類，專輯不會被拆散。", alt: "封面排成格狀的專輯畫面" },
        { id: "sound", title: "調整音質", body: "10 頻段等化器和壓縮器。歌曲之間可選擇無縫播放或淡入淡出。", alt: "10 頻段等化器畫面" },
        { id: "theme", title: "挑選顏色", body: "可切換淺色與深色，並選擇強調色。也可以用 JSON 製作自己的佈景主題。", alt: "佈景主題設定畫面" },
        { id: "language", title: "選擇語言", body: "支援 9 種顯示語言。在設定中選擇後立即生效。", alt: "日文介面的 kawaiiplayer2" },
      ],
    },
    light: {
      title: "輕巧，看數字。",
      rows: [
        ["視窗出現所需時間", "約 0.5 秒"],
        ["待機時的記憶體", "約 110 MB"],
        ["待機時的 CPU", "低於 1%"],
        ["播放音樂時的 CPU", "2% 至 3%"],
      ],
      note: "由作者在 Windows 11 電腦上測量發行版而得。CPU 以單一核心為 100% 計算，會因電腦而異。",
    },
    more: {
      title: "還有更多。",
      shotAlt: "迷你視窗：只有封面、曲名和控制按鈕的無邊框小視窗。",
      rows: [
        ["影片", "切換字幕和音軌、進度列預覽、HDR 偵測。"],
        ["頻道", "新增 M3U 檔案後，即可從清單播放電視和廣播串流。"],
        ["迷你視窗", "永遠置頂的無邊框小視窗。"],
        ["鎖定畫面與媒體鍵", "顯示曲名和封面，鍵盤和耳機按鍵均可控制。"],
        ["Discord", "可在個人檔案中顯示正在播放的歌曲，也可以關閉。"],
        ["預設應用程式", "按兩下音樂和影片檔案即可開啟。"],
      ],
    },
    close: {
      title: "下載",
      lead: "適用於 Windows 10 / 11。",
      button: "下載 Windows 版",
      version: "版本",
      pending: "下載頁面準備中。",
      smartscreen: "安裝程式未經程式碼簽署，首次執行時 Windows SmartScreen 可能會發出警告。",
      shotAlt: "正在播放的畫面，封面和曲名顯示得很大。",
    },
    archive: {
      link: "歷史版本",
      title: "封存",
      lead: "kawaiiplayer2 迄今發布的所有版本。",
      latest: "最新",
      download: "下載",
      changes: "更新內容",
      size: "大小",
      back: "← 回到首頁",
      notes: { "0.2.1": ["更新了應用程式圖示。"], "0.2.0": ["改良了安裝程式。", "新增繁體中文顯示語言。"], "0.1.0": ["首次發布。"] },
    },
    footer: { text: FOOT, mascotAlt: "kawaiiplayer2 的角色" },
  },

  ko: {
    title: "kawaiiplayer2 | 귀엽고 가벼운 음악·동영상 플레이어",
    description: "음악도 동영상도 채널도, 하나의 창에서. 귀엽고 가벼운 Windows용 플레이어.",
    nav: { features: "기능", light: "가벼움", needs: "사용 환경", download: "다운로드", language: "언어", skip: "본문으로 이동", onPage: "페이지 내" },
    hero: {
      title: "귀엽고,|가볍습니다.",
      kind: "음악·동영상 플레이어",
      lead: "음악도 동영상도 채널도, 하나의 창에서. Windows용 플레이어입니다.",
      primary: "다운로드",
      platform: "Windows 10 / 11 (64비트)",
      secondary: "기능 보기",
      shotAlt: "다크 테마의 kawaiiplayer2: 곡 목록과 재생 중인 곡을 보여 주는 하단 바.",
    },
    needs: {
      title: "사용 환경",
      artAlt: "설치 마법사 옆에 표시되는 이미지",
      lead: "설치하는 데 특별한 것은 필요 없습니다.",
      rows: [
        ["운영 체제", "Windows 10 / 11 (64비트)"],
        ["설치 파일", "약 96 MB"],
        ["지원 파일", "음악 12종, 동영상 13종의 확장자"],
        ["표시 언어", "일본어, 영어, 중국어(간체·번체), 한국어, 독일어, 프랑스어, 이탈리아어, 스페인어"],
        ["제거", "설정과 라이브러리를 남길지 지울지 선택할 수 있습니다"],
      ],
    },
    features: {
      title: "하나씩 살펴보기.",
      panels: [
        { id: "albums", title: "앨범으로 고르기", body: "폴더를 고르기만 하면 표지가 있는 라이브러리가 만들어집니다. 아티스트별로 묶여 앨범이 흩어지지 않습니다.", alt: "표지가 격자로 늘어선 앨범 화면" },
        { id: "sound", title: "소리 다듬기", body: "10밴드 이퀄라이저와 컴프레서. 곡 사이는 갭리스 재생이나 크로스페이드를 고를 수 있습니다.", alt: "10밴드 이퀄라이저 화면" },
        { id: "theme", title: "색 고르기", body: "라이트와 다크, 강조색을 바꿀 수 있습니다. 나만의 테마도 JSON으로 만들 수 있습니다.", alt: "테마 설정 화면" },
        { id: "language", title: "언어 고르기", body: "표시 언어는 9가지. 설정에서 고르면 바로 바뀝니다.", alt: "일본어로 표시된 kawaiiplayer2" },
      ],
    },
    light: {
      title: "가벼움을 숫자로.",
      rows: [
        ["창이 뜰 때까지", "약 0.5초"],
        ["대기 중 메모리", "약 110 MB"],
        ["대기 중 CPU", "1% 미만"],
        ["음악 재생 중 CPU", "2~3%"],
      ],
      note: "제작자가 Windows 11 PC에서 릴리스 빌드를 측정한 값입니다. CPU는 코어 1개를 100%로 본 비율이며, 환경에 따라 달라집니다.",
    },
    more: {
      title: "그 밖에도.",
      shotAlt: "미니 창: 표지, 곡명, 조작 버튼만 있는 테두리 없는 작은 창.",
      rows: [
        ["동영상", "자막과 오디오 트랙 전환, 탐색 막대 미리보기, HDR 감지."],
        ["채널", "M3U 파일을 추가하면 TV와 라디오 스트림을 목록에서 재생할 수 있습니다."],
        ["미니 창", "항상 맨 앞에 떠 있는 테두리 없는 작은 창."],
        ["잠금 화면과 미디어 키", "곡명과 표지를 표시하고, 키보드와 헤드폰 버튼으로 조작할 수 있습니다."],
        ["Discord", "재생 중인 곡을 프로필에 표시할 수 있고, 끌 수도 있습니다."],
        ["기본 앱", "음악과 동영상 파일을 더블클릭으로 열 수 있습니다."],
      ],
    },
    close: {
      title: "다운로드",
      lead: "Windows 10 / 11용.",
      button: "Windows용 다운로드",
      version: "버전",
      pending: "배포 페이지를 준비 중입니다.",
      smartscreen: "설치 파일에 코드 서명이 없어, 처음 실행할 때 Windows SmartScreen이 경고를 표시할 수 있습니다.",
      shotAlt: "재생 중 화면. 표지와 곡명이 크게 표시됩니다.",
    },
    archive: {
      link: "이전 버전",
      title: "보관함",
      lead: "지금까지 공개된 kawaiiplayer2의 모든 버전입니다.",
      latest: "최신",
      download: "다운로드",
      changes: "변경 사항",
      size: "크기",
      back: "← 첫 화면으로",
      notes: { "0.2.1": ["앱 아이콘을 새롭게 했습니다."], "0.2.0": ["설치 프로그램을 개선했습니다.", "표시 언어에 번체 중국어(繁體中文)를 추가했습니다."], "0.1.0": ["첫 공개."] },
    },
    footer: { text: FOOT, mascotAlt: "kawaiiplayer2 캐릭터" },
  },

  de: {
    title: "kawaiiplayer2 | ein niedlicher, leichter Musik- und Videoplayer",
    description: "Musik, Video und Kanäle in einem Fenster. Ein niedlicher und leichter Player für Windows.",
    nav: { features: "Funktionen", light: "Leichtigkeit", needs: "Voraussetzungen", download: "Herunterladen", language: "Sprache", skip: "Zum Inhalt springen", onPage: "Auf dieser Seite" },
    hero: {
      title: "niedlich,|und leicht.",
      kind: "Musik- und Videoplayer",
      lead: "Musik, Video und Kanäle in einem Fenster. Ein Player für Windows.",
      primary: "Herunterladen",
      platform: "Windows 10 / 11 (64-Bit)",
      secondary: "Funktionen ansehen",
      shotAlt: "kawaiiplayer2 im dunklen Design: eine Titelliste und die Leiste mit dem laufenden Titel.",
    },
    needs: {
      title: "Voraussetzungen",
      artAlt: "Das Bild neben den Installationsschritten",
      lead: "Für die Installation braucht es nichts Besonderes.",
      rows: [
        ["System", "Windows 10 / 11 (64-Bit)"],
        ["Installer", "Etwa 96 MB"],
        ["Dateitypen", "12 Musik- und 13 Videoendungen"],
        ["Sprachen", "Japanisch, Englisch, Chinesisch (vereinfacht und traditionell), Koreanisch, Deutsch, Französisch, Italienisch und Spanisch"],
        ["Deinstallation", "Du entscheidest, ob Einstellungen und Bibliothek bleiben"],
      ],
    },
    features: {
      title: "Ein Blick darauf.",
      panels: [
        { id: "albums", title: "Nach Album wählen", body: "Ordner wählen, und die Bibliothek erscheint mit Covern. Titel sammeln sich beim Künstler, Alben bleiben zusammen.", alt: "Die Albumansicht mit Covern im Raster" },
        { id: "sound", title: "Den Klang formen", body: "Ein 10-Band-Equalizer und ein Kompressor. Zwischen den Titeln wählst du Gapless-Wiedergabe oder Überblendung.", alt: "Der 10-Band-Equalizer" },
        { id: "theme", title: "Eine Farbe wählen", body: "Wechsle zwischen hell und dunkel und wähle eine Akzentfarbe. Ein eigenes Design schreibst du in JSON.", alt: "Die Design-Einstellungen" },
        { id: "language", title: "Eine Sprache wählen", body: "Neun Anzeigesprachen. In den Einstellungen wählen, und es wechselt sofort.", alt: "kawaiiplayer2 auf Japanisch" },
      ],
    },
    light: {
      title: "Leicht, in Zahlen.",
      rows: [
        ["Bis das Fenster erscheint", "etwa 0,5 s"],
        ["Speicher im Leerlauf", "etwa 110 MB"],
        ["CPU im Leerlauf", "unter 1 %"],
        ["CPU bei Musikwiedergabe", "2 bis 3 %"],
      ],
      note: "Vom Autor auf einem Windows-11-PC mit dem Release-Build gemessen. Die CPU ist ein Anteil eines Kerns und kann bei dir abweichen.",
    },
    more: {
      title: "Und mehr.",
      shotAlt: "Das Minifenster: ein kleiner rahmenloser Player mit Cover, Titel und Bedienelementen.",
      rows: [
        ["Video", "Untertitel- und Tonspurwechsel, Vorschau in der Suchleiste und HDR-Erkennung."],
        ["Kanäle", "M3U-Datei hinzufügen und TV- und Radiostreams aus einer Liste abspielen."],
        ["Minifenster", "Ein kleines rahmenloses Fenster, das im Vordergrund bleibt."],
        ["Sperrbildschirm und Medientasten", "Zeigt Titel und Cover. Tasten von Tastatur und Kopfhörern funktionieren."],
        ["Discord", "Zeige im Profil, was läuft, oder schalte es aus."],
        ["Standard-App", "Musik- und Videodateien per Doppelklick öffnen."],
      ],
    },
    close: {
      title: "Herunterladen",
      lead: "Für Windows 10 / 11.",
      button: "Für Windows herunterladen",
      version: "Version",
      pending: "Die Download-Seite ist noch nicht fertig.",
      smartscreen: "Der Installer ist nicht code-signiert. Windows SmartScreen kann beim ersten Start warnen.",
      shotAlt: "Die Wiedergabeansicht mit großem Cover und Titel.",
    },
    archive: {
      link: "Frühere Versionen",
      title: "Archiv",
      lead: "Alle bisher veröffentlichten Versionen von kawaiiplayer2.",
      latest: "Aktuell",
      download: "Herunterladen",
      changes: "Änderungen",
      size: "Größe",
      back: "← Zur Startseite",
      notes: { "0.2.1": ["App-Symbol erneuert."], "0.2.0": ["Installationsprogramm überarbeitet.", "Traditionelles Chinesisch (繁體中文) als Anzeigesprache hinzugefügt."], "0.1.0": ["Erstveröffentlichung."] },
    },
    footer: { text: FOOT, mascotAlt: "Die Figur von kawaiiplayer2" },
  },

  fr: {
    title: "kawaiiplayer2 | un lecteur de musique et de vidéo mignon et léger",
    description: "Musique, vidéo et chaînes dans une seule fenêtre. Un lecteur mignon et léger pour Windows.",
    nav: { features: "fonctions", light: "légèreté", needs: "configuration", download: "télécharger", language: "langue", skip: "Aller au contenu", onPage: "Sur cette page" },
    hero: {
      title: "mignon,|et léger.",
      kind: "lecteur de musique et de vidéo",
      lead: "Musique, vidéo et chaînes dans une seule fenêtre. Un lecteur pour Windows.",
      primary: "télécharger",
      platform: "Windows 10 / 11 (64 bits)",
      secondary: "voir les fonctions",
      shotAlt: "kawaiiplayer2 en thème sombre : une liste de titres et la barre du morceau en cours.",
    },
    needs: {
      title: "configuration",
      artAlt: "L'image à côté des étapes de l'installateur",
      lead: "Rien de particulier pour l'installer.",
      rows: [
        ["système", "Windows 10 / 11 (64 bits)"],
        ["installateur", "Environ 96 Mo"],
        ["types de fichiers", "12 extensions musicales et 13 vidéo"],
        ["langues", "Japonais, anglais, chinois (simplifié et traditionnel), coréen, allemand, français, italien et espagnol"],
        ["désinstallation", "Vous choisissez de garder ou non vos réglages et votre bibliothèque"],
      ],
    },
    features: {
      title: "Un coup d'œil.",
      panels: [
        { id: "albums", title: "Choisir par album", body: "Choisissez un dossier et votre bibliothèque apparaît avec ses pochettes. Les titres se regroupent par artiste, les albums restent ensemble.", alt: "L'écran des albums avec les pochettes en grille" },
        { id: "sound", title: "Façonner le son", body: "Un égaliseur 10 bandes et un compresseur. Entre les titres, choisissez la lecture sans coupure ou un fondu enchaîné.", alt: "L'écran de l'égaliseur 10 bandes" },
        { id: "theme", title: "Choisir une couleur", body: "Passez du clair au sombre et choisissez une couleur d'accent. Vous pouvez écrire votre propre thème en JSON.", alt: "Les réglages du thème" },
        { id: "language", title: "Choisir une langue", body: "Neuf langues d'affichage. Choisissez-en une dans les réglages, le changement est immédiat.", alt: "kawaiiplayer2 affiché en japonais" },
      ],
    },
    light: {
      title: "La légèreté, en chiffres.",
      rows: [
        ["avant l'apparition de la fenêtre", "environ 0,5 s"],
        ["mémoire au repos", "environ 110 Mo"],
        ["CPU au repos", "moins de 1 %"],
        ["CPU en lecture de musique", "2 à 3 %"],
      ],
      note: "Mesuré par l'auteur sur un PC Windows 11 avec la version de production. Le CPU est une part d'un cœur et variera sur votre machine.",
    },
    more: {
      title: "Et aussi.",
      shotAlt: "La mini-fenêtre : un petit lecteur sans cadre avec la pochette, le titre et les commandes.",
      rows: [
        ["vidéo", "Changement de sous-titres et de piste audio, aperçus sur la barre de lecture et détection HDR."],
        ["chaînes", "Ajoutez un fichier M3U et lisez des flux TV et radio depuis une liste."],
        ["mini-fenêtre", "Une petite fenêtre sans cadre qui reste au premier plan."],
        ["écran de verrouillage et touches média", "Affiche le titre et la pochette. Les touches du clavier et du casque fonctionnent."],
        ["Discord", "Affichez le titre en cours sur votre profil, ou désactivez-le."],
        ["application par défaut", "Ouvrez les fichiers musicaux et vidéo d'un double-clic."],
      ],
    },
    close: {
      title: "télécharger",
      lead: "Pour Windows 10 / 11.",
      button: "Télécharger pour Windows",
      version: "version",
      pending: "La page de téléchargement n'est pas encore prête.",
      smartscreen: "L'installateur n'est pas signé : Windows SmartScreen peut afficher un avertissement au premier lancement.",
      shotAlt: "L'écran de lecture avec la pochette et le titre en grand.",
    },
    archive: {
      link: "Versions précédentes",
      title: "Archives",
      lead: "Toutes les versions de kawaiiplayer2 publiées à ce jour.",
      latest: "Dernière",
      download: "Télécharger",
      changes: "Modifications",
      size: "Taille",
      back: "← Retour à l'accueil",
      notes: { "0.2.1": ["Nouvelle icône de l'application."], "0.2.0": ["Programme d'installation remanié.", "Ajout du chinois traditionnel (繁體中文) comme langue d'affichage."], "0.1.0": ["Première version."] },
    },
    footer: { text: FOOT, mascotAlt: "Le personnage de kawaiiplayer2" },
  },

  it: {
    title: "kawaiiplayer2 | un lettore di musica e video carino e leggero",
    description: "Musica, video e canali in una sola finestra. Un lettore carino e leggero per Windows.",
    nav: { features: "funzioni", light: "leggerezza", needs: "requisiti", download: "scarica", language: "lingua", skip: "Vai al contenuto", onPage: "In questa pagina" },
    hero: {
      title: "carino,|e leggero.",
      kind: "lettore di musica e video",
      lead: "Musica, video e canali in una sola finestra. Un lettore per Windows.",
      primary: "scarica",
      platform: "Windows 10 / 11 (64 bit)",
      secondary: "scopri le funzioni",
      shotAlt: "kawaiiplayer2 con tema scuro: un elenco di brani e la barra del brano in riproduzione.",
    },
    needs: {
      title: "requisiti",
      artAlt: "L'immagine accanto ai passaggi del programma di installazione",
      lead: "Per installarlo non serve nulla di speciale.",
      rows: [
        ["sistema", "Windows 10 / 11 (64 bit)"],
        ["programma di installazione", "Circa 96 MB"],
        ["tipi di file", "12 estensioni musicali e 13 video"],
        ["lingue", "Giapponese, inglese, cinese (semplificato e tradizionale), coreano, tedesco, francese, italiano e spagnolo"],
        ["disinstallazione", "Scegli tu se tenere impostazioni e libreria"],
      ],
    },
    features: {
      title: "Uno sguardo.",
      panels: [
        { id: "albums", title: "Scegli per album", body: "Scegli una cartella e la libreria appare con le copertine. I brani si raccolgono per artista e gli album restano uniti.", alt: "La schermata degli album con le copertine in griglia" },
        { id: "sound", title: "Modella il suono", body: "Un equalizzatore a 10 bande e un compressore. Tra i brani scegli la riproduzione senza pause o la dissolvenza incrociata.", alt: "La schermata dell'equalizzatore a 10 bande" },
        { id: "theme", title: "Scegli un colore", body: "Passa dal chiaro allo scuro e scegli un colore d'accento. Puoi scrivere un tuo tema in JSON.", alt: "Le impostazioni del tema" },
        { id: "language", title: "Scegli una lingua", body: "Nove lingue di visualizzazione. Scegline una nelle impostazioni e cambia subito.", alt: "kawaiiplayer2 mostrato in giapponese" },
      ],
    },
    light: {
      title: "Leggero, in numeri.",
      rows: [
        ["prima che appaia la finestra", "circa 0,5 s"],
        ["memoria a riposo", "circa 110 MB"],
        ["CPU a riposo", "meno dell'1%"],
        ["CPU durante la musica", "dal 2 al 3%"],
      ],
      note: "Misurato dall'autore su un PC Windows 11 con la build di rilascio. La CPU è una quota di un core e sul tuo computer può variare.",
    },
    more: {
      title: "E altro.",
      shotAlt: "La mini finestra: un piccolo lettore senza cornice con copertina, titolo e comandi.",
      rows: [
        ["video", "Cambio di sottotitoli e tracce audio, anteprime sulla barra di avanzamento e rilevamento HDR."],
        ["canali", "Aggiungi un file M3U e riproduci flussi TV e radio da un elenco."],
        ["mini finestra", "Una piccola finestra senza cornice che resta in primo piano."],
        ["schermata di blocco e tasti multimediali", "Mostra titolo e copertina. Funzionano i tasti di tastiera e cuffie."],
        ["Discord", "Mostra nel profilo cosa stai ascoltando, oppure disattivalo."],
        ["app predefinita", "Apri i file musicali e video con un doppio clic."],
      ],
    },
    close: {
      title: "scarica",
      lead: "Per Windows 10 / 11.",
      button: "Scarica per Windows",
      version: "versione",
      pending: "La pagina di download non è ancora pronta.",
      smartscreen: "Il programma di installazione non è firmato: Windows SmartScreen può avvisarti al primo avvio.",
      shotAlt: "La schermata di riproduzione con copertina e titolo in grande.",
    },
    archive: {
      link: "Versioni precedenti",
      title: "Archivio",
      lead: "Tutte le versioni di kawaiiplayer2 pubblicate finora.",
      latest: "Ultima",
      download: "Scarica",
      changes: "Modifiche",
      size: "Dimensione",
      back: "← Torna alla home",
      notes: { "0.2.1": ["Rinnovata l'icona dell'app."], "0.2.0": ["Programma di installazione rivisto.", "Aggiunto il cinese tradizionale (繁體中文) come lingua di visualizzazione."], "0.1.0": ["Prima versione."] },
    },
    footer: { text: FOOT, mascotAlt: "Il personaggio di kawaiiplayer2" },
  },

  es: {
    title: "kawaiiplayer2 | un reproductor de música y vídeo lindo y ligero",
    description: "Música, vídeo y canales en una sola ventana. Un reproductor lindo y ligero para Windows.",
    nav: { features: "funciones", light: "ligereza", needs: "requisitos", download: "descargar", language: "idioma", skip: "Saltar al contenido", onPage: "En esta página" },
    hero: {
      title: "lindo,|y ligero.",
      kind: "reproductor de música y vídeo",
      lead: "Música, vídeo y canales en una sola ventana. Un reproductor para Windows.",
      primary: "descargar",
      platform: "Windows 10 / 11 (64 bits)",
      secondary: "ver las funciones",
      shotAlt: "kawaiiplayer2 con tema oscuro: una lista de canciones y la barra de la canción que suena.",
    },
    needs: {
      title: "requisitos",
      artAlt: "La imagen junto a los pasos del instalador",
      lead: "No hace falta nada especial para instalarlo.",
      rows: [
        ["sistema", "Windows 10 / 11 (64 bits)"],
        ["instalador", "Unos 96 MB"],
        ["tipos de archivo", "12 extensiones de música y 13 de vídeo"],
        ["idiomas", "Japonés, inglés, chino (simplificado y tradicional), coreano, alemán, francés, italiano y español"],
        ["desinstalación", "Tú eliges si conservar los ajustes y la biblioteca"],
      ],
    },
    features: {
      title: "Échale un vistazo.",
      panels: [
        { id: "albums", title: "Elige por álbum", body: "Elige una carpeta y aparece tu biblioteca con sus portadas. Las canciones se agrupan por artista y los álbumes no se separan.", alt: "La pantalla de álbumes con las portadas en cuadrícula" },
        { id: "sound", title: "Da forma al sonido", body: "Un ecualizador de 10 bandas y un compresor. Entre canciones, elige reproducción sin pausas o fundido cruzado.", alt: "La pantalla del ecualizador de 10 bandas" },
        { id: "theme", title: "Elige un color", body: "Cambia entre claro y oscuro y elige un color de acento. Puedes escribir tu propio tema en JSON.", alt: "Los ajustes del tema" },
        { id: "language", title: "Elige un idioma", body: "Nueve idiomas de interfaz. Elige uno en los ajustes y cambia al instante.", alt: "kawaiiplayer2 mostrado en japonés" },
      ],
    },
    light: {
      title: "Ligero, en números.",
      rows: [
        ["hasta que aparece la ventana", "unos 0,5 s"],
        ["memoria en reposo", "unos 110 MB"],
        ["CPU en reposo", "menos del 1 %"],
        ["CPU reproduciendo música", "del 2 al 3 %"],
      ],
      note: "Medido por el autor en un PC con Windows 11 con la versión de lanzamiento. La CPU es una parte de un núcleo y variará en tu equipo.",
    },
    more: {
      title: "Y más.",
      shotAlt: "La miniventana: un pequeño reproductor sin marco con portada, título y controles.",
      rows: [
        ["vídeo", "Cambio de subtítulos y pistas de audio, vistas previas en la barra de búsqueda y detección de HDR."],
        ["canales", "Añade un archivo M3U y reproduce emisiones de TV y radio desde una lista."],
        ["miniventana", "Una pequeña ventana sin marco que se queda delante."],
        ["pantalla de bloqueo y teclas multimedia", "Muestra el título y la portada. Funcionan las teclas del teclado y de los auriculares."],
        ["Discord", "Muestra en tu perfil lo que suena, o desactívalo."],
        ["aplicación predeterminada", "Abre archivos de música y vídeo con doble clic."],
      ],
    },
    close: {
      title: "descargar",
      lead: "Para Windows 10 / 11.",
      button: "Descargar para Windows",
      version: "versión",
      pending: "La página de descarga aún no está lista.",
      smartscreen: "El instalador no está firmado: Windows SmartScreen puede avisar la primera vez que lo ejecutes.",
      shotAlt: "La pantalla de reproducción con la portada y el título en grande.",
    },
    archive: {
      link: "Versiones anteriores",
      title: "Archivo",
      lead: "Todas las versiones de kawaiiplayer2 publicadas hasta ahora.",
      latest: "Última",
      download: "Descargar",
      changes: "Cambios",
      size: "Tamaño",
      back: "← Volver al inicio",
      notes: { "0.2.1": ["Icono de la aplicación renovado."], "0.2.0": ["Instalador renovado.", "Añadido el chino tradicional (繁體中文) como idioma de la interfaz."], "0.1.0": ["Primera versión."] },
    },
    footer: { text: FOOT, mascotAlt: "El personaje de kawaiiplayer2" },
  },
};

/** アーカイブページの場所 */
export const archivePathFor = (l: Lang) => pathFor(l) + "archive/";

/** HTML の lang 属性・hreflang (中国語は文字の種類まで) */
export const htmlLang = (l: Lang) => (l === "zh" ? "zh-Hans" : l === "tw" ? "zh-Hant" : l);
