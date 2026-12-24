import type {
  SecurityFinding,
  RouterVulnFinding,
  RouterCheck,
  CameraFinding,
  PrivacyFinding,
} from "../types";

/**
 * Translations for dynamic messages produced by the Rust backend
 * (security findings, router checks, camera reasons, privacy findings and
 * timeline event details). English is the source language and is returned
 * as-is; other locales are looked up here and fall back to the source string
 * when a message is unknown (e.g. user-defined automation text).
 *
 * Keep keys in sync with crates/openfing-core/src/{scanner,network}/*.rs.
 */

type BackendLocale = "zh-CN" | "zh-TW" | "ja" | "ko";

const LOCALE_INDEX: Record<BackendLocale, 0 | 1 | 2 | 3> = {
  "zh-CN": 0,
  "zh-TW": 1,
  ja: 2,
  ko: 3,
};

// [zh-CN, zh-TW, ja, ko]
const MESSAGES: Record<string, [string, string, string, string]> = {
  "FTP service exposed": ["FTP 服务暴露", "FTP 服務暴露", "FTP サービスが公開されています", "FTP 서비스 노출"],
  "FTP transmits credentials and data in cleartext": ["FTP 以明文传输凭据和数据", "FTP 以明文傳輸憑證與資料", "FTP は認証情報とデータを平文で送信します", "FTP는 자격 증명과 데이터를 평문으로 전송합니다"],
  "Replace with SFTP or SCP for file transfers": ["请改用 SFTP 或 SCP 传输文件", "請改用 SFTP 或 SCP 傳輸檔案", "ファイル転送には SFTP または SCP を使用してください", "파일 전송에는 SFTP 또는 SCP를 사용하세요"],
  "Telnet service exposed": ["Telnet 服务暴露", "Telnet 服務暴露", "Telnet サービスが公開されています", "Telnet 서비스 노출"],
  "Telnet transmits all data including passwords in cleartext": ["Telnet 以明文传输包括密码在内的所有数据", "Telnet 以明文傳輸包含密碼在內的所有資料", "Telnet はパスワードを含むすべてのデータを平文で送信します", "Telnet은 비밀번호를 포함한 모든 데이터를 평문으로 전송합니다"],
  "Disable Telnet and use SSH (port 22) instead": ["请禁用 Telnet，改用 SSH（端口 22）", "請停用 Telnet，改用 SSH（連接埠 22）", "Telnet を無効にし、SSH（ポート 22）を使用してください", "Telnet을 비활성화하고 SSH(포트 22)를 사용하세요"],
  "SMTP service exposed": ["SMTP 服务暴露", "SMTP 服務暴露", "SMTP サービスが公開されています", "SMTP 서비스 노출"],
  "Open SMTP can be abused for spam relay if not properly configured": ["若配置不当，开放的 SMTP 可能被滥用作垃圾邮件中继", "若設定不當，開放的 SMTP 可能被濫用作垃圾郵件轉送", "適切に設定されていない場合、オープンな SMTP はスパムの中継に悪用される可能性があります", "적절히 구성되지 않은 개방형 SMTP는 스팸 릴레이로 악용될 수 있습니다"],
  "Ensure SMTP requires authentication and is not an open relay": ["请确保 SMTP 需要认证且不是开放中继", "請確認 SMTP 需要驗證且不是開放轉送", "SMTP に認証を必須とし、オープンリレーにならないようにしてください", "SMTP가 인증을 요구하고 오픈 릴레이가 아니도록 하세요"],
  "Microsoft RPC exposed": ["Microsoft RPC 暴露", "Microsoft RPC 暴露", "Microsoft RPC が公開されています", "Microsoft RPC 노출"],
  "Port 135 is commonly targeted by Windows malware and worms": ["端口 135 常被 Windows 恶意软件和蠕虫攻击", "連接埠 135 常被 Windows 惡意軟體與蠕蟲攻擊", "ポート 135 は Windows のマルウェアやワームの攻撃対象としてよく狙われます", "포트 135는 Windows 악성코드와 웜의 주요 공격 대상입니다"],
  "Block port 135 at the firewall unless explicitly needed": ["除非确有需要，请在防火墙阻止端口 135", "除非確有需要，請在防火牆封鎖連接埠 135", "明示的に必要でない限り、ファイアウォールでポート 135 をブロックしてください", "명시적으로 필요하지 않은 한 방화벽에서 포트 135를 차단하세요"],
  "SMB/CIFS file sharing exposed": ["SMB/CIFS 文件共享暴露", "SMB/CIFS 檔案共用暴露", "SMB/CIFS ファイル共有が公開されています", "SMB/CIFS 파일 공유 노출"],
  "SMB ports are frequent targets for ransomware (WannaCry, EternalBlue)": ["SMB 端口是勒索软件（WannaCry、EternalBlue）的常见目标", "SMB 連接埠是勒索軟體（WannaCry、EternalBlue）的常見目標", "SMB ポートはランサムウェア（WannaCry、EternalBlue）の標的として頻繁に狙われます", "SMB 포트는 랜섬웨어(WannaCry, EternalBlue)의 빈번한 공격 대상입니다"],
  "Disable SMBv1, restrict access to trusted networks only": ["请禁用 SMBv1，并仅允许可信网络访问", "請停用 SMBv1，並僅允許可信網路存取", "SMBv1 を無効にし、信頼できるネットワークのみにアクセスを制限してください", "SMBv1을 비활성화하고 신뢰할 수 있는 네트워크에서만 접근하도록 하세요"],
  "Microsoft SQL Server exposed": ["Microsoft SQL Server 暴露", "Microsoft SQL Server 暴露", "Microsoft SQL Server が公開されています", "Microsoft SQL Server 노출"],
  "Database port accessible from the network — risk of data breach": ["数据库端口可从网络访问——存在数据泄露风险", "資料庫連接埠可從網路存取——存在資料外洩風險", "データベースポートがネットワークからアクセス可能です — データ漏洩のリスクがあります", "데이터베이스 포트가 네트워크에서 접근 가능합니다 — 데이터 유출 위험이 있습니다"],
  "Restrict to localhost or trusted IPs, use firewall rules": ["请限制为 localhost 或可信 IP，并配置防火墙规则", "請限制為 localhost 或可信 IP，並設定防火牆規則", "localhost または信頼できる IP に制限し、ファイアウォールルールを使用してください", "localhost 또는 신뢰할 수 있는 IP로 제한하고 방화벽 규칙을 사용하세요"],
  "MySQL database exposed": ["MySQL 数据库暴露", "MySQL 資料庫暴露", "MySQL データベースが公開されています", "MySQL 데이터베이스 노출"],
  "Remote Desktop exposed": ["远程桌面暴露", "遠端桌面暴露", "リモートデスクトップが公開されています", "원격 데스크톱 노출"],
  "RDP is frequently targeted by brute-force attacks and BlueKeep exploits": ["RDP 经常成为暴力破解和 BlueKeep 漏洞利用的目标", "RDP 經常成為暴力破解與 BlueKeep 漏洞利用的目標", "RDP はブルートフォース攻撃や BlueKeep エクスプロイトの標的として頻繁に狙われます", "RDP는 무차별 대입 공격과 BlueKeep 악용의 빈번한 대상입니다"],
  "Use VPN for remote access, enable NLA, restrict by IP": ["远程访问请使用 VPN，启用 NLA，并按 IP 限制", "遠端存取請使用 VPN，啟用 NLA，並依 IP 限制", "リモートアクセスには VPN を使用し、NLA を有効にし、IP で制限してください", "원격 접속에는 VPN을 사용하고 NLA를 활성화하며 IP별로 제한하세요"],
  "PostgreSQL database exposed": ["PostgreSQL 数据库暴露", "PostgreSQL 資料庫暴露", "PostgreSQL データベースが公開されています", "PostgreSQL 데이터베이스 노출"],
  "VNC remote access exposed": ["VNC 远程访问暴露", "VNC 遠端存取暴露", "VNC リモートアクセスが公開されています", "VNC 원격 접속 노출"],
  "VNC often lacks encryption and is vulnerable to brute-force": ["VNC 通常缺少加密，且易受暴力破解", "VNC 通常缺少加密，且易受暴力破解", "VNC は暗号化に欠けることが多く、ブルートフォース攻撃に脆弱です", "VNC는 암호화가 없는 경우가 많고 무차별 대입 공격에 취약합니다"],
  "Use SSH tunnel or VPN, set strong passwords": ["请使用 SSH 隧道或 VPN，并设置强密码", "請使用 SSH 通道或 VPN，並設定強密碼", "SSH トンネルまたは VPN を使用し、強力なパスワードを設定してください", "SSH 터널 또는 VPN을 사용하고 강력한 비밀번호를 설정하세요"],
  "Redis database exposed": ["Redis 数据库暴露", "Redis 資料庫暴露", "Redis データベースが公開されています", "Redis 데이터베이스 노출"],
  "Redis with no auth allows arbitrary command execution": ["未启用认证的 Redis 允许执行任意命令", "未啟用驗證的 Redis 允許執行任意命令", "認証なしの Redis は任意のコマンド実行を許可します", "인증이 없는 Redis는 임의 명령 실행을 허용합니다"],
  "Require authentication, bind to localhost only": ["要求启用认证，并仅绑定 localhost", "要求啟用驗證，並僅繫結 localhost", "認証を必須にし、localhost のみにバインドしてください", "인증을 요구하고 localhost에만 바인딩하세요"],
  "Alternative HTTP port open": ["备用 HTTP 端口开放", "備用 HTTP 連接埠開放", "代替 HTTP ポートが開いています", "대체 HTTP 포트 열림"],
  "Non-standard HTTP port may indicate admin panels or proxy services": ["非标准 HTTP 端口可能意味着管理面板或代理服务", "非標準 HTTP 連接埠可能代表管理面板或代理服務", "非標準の HTTP ポートは管理パネルやプロキシサービスを示している可能性があります", "비표준 HTTP 포트는 관리 패널이나 프록시 서비스를 나타낼 수 있습니다"],
  "Verify the service is intentional and properly secured": ["请确认该服务是有意开启并已妥善保护", "請確認該服務是有意開啟並已妥善保護", "このサービスが意図的かつ適切に保護されていることを確認してください", "이 서비스가 의도적이고 적절히 보호되고 있는지 확인하세요"],
  "Memcached exposed": ["Memcached 暴露", "Memcached 暴露", "Memcached が公開されています", "Memcached 노출"],
  "Memcached without auth can be used for DDoS amplification attacks": ["未启用认证的 Memcached 可被用于 DDoS 放大攻击", "未啟用驗證的 Memcached 可被用於 DDoS 放大攻擊", "認証なしの Memcached は DDoS 増幅攻撃に悪用される可能性があります", "인증이 없는 Memcached는 DDoS 증폭 공격에 악용될 수 있습니다"],
  "Bind to localhost, disable UDP, require authentication": ["请绑定 localhost，禁用 UDP，并启用认证", "請繫結 localhost，停用 UDP，並啟用驗證", "localhost にバインドし、UDP を無効にし、認証を必須にしてください", "localhost에 바인딩하고 UDP를 비활성화하며 인증을 요구하세요"],
  "MongoDB exposed": ["MongoDB 暴露", "MongoDB 暴露", "MongoDB が公開されています", "MongoDB 노출"],
  "MongoDB without auth allows full database access — frequent ransomware target": ["未启用认证的 MongoDB 允许完全访问数据库——常成为勒索软件目标", "未啟用驗證的 MongoDB 允許完整存取資料庫——常成為勒索軟體目標", "認証なしの MongoDB はデータベースへの完全なアクセスを許可します — ランサムウェアの標的になりやすいです", "인증이 없는 MongoDB는 전체 데이터베이스 접근을 허용합니다 — 랜섬웨어의 빈번한 표적입니다"],
  "Enable authentication, bind to localhost, enable TLS": ["请启用认证，绑定 localhost，并启用 TLS", "請啟用驗證，繫結 localhost，並啟用 TLS", "認証を有効にし、localhost にバインドし、TLS を有効にしてください", "인증을 활성화하고 localhost에 바인딩하며 TLS를 활성화하세요"],
  "Telnet enabled on router": ["路由器启用了 Telnet", "路由器啟用了 Telnet", "ルーターで Telnet が有効です", "라우터에서 Telnet이 활성화되어 있습니다"],
  "Telnet transmits all data including passwords in cleartext. Attackers on the network can intercept credentials.": ["Telnet 以明文传输包括密码在内的所有数据，网络中的攻击者可截获凭据。", "Telnet 以明文傳輸包含密碼在內的所有資料，網路中的攻擊者可截獲憑證。", "Telnet はパスワードを含むすべてのデータを平文で送信します。ネットワーク上の攻撃者が認証情報を傍受できます。", "Telnet은 비밀번호를 포함한 모든 데이터를 평문으로 전송합니다. 네트워크의 공격자가 자격 증명을 가로챌 수 있습니다."],
  "Disable Telnet and use SSH (port 22) for management.": ["请禁用 Telnet，改用 SSH（端口 22）进行管理。", "請停用 Telnet，改用 SSH（連接埠 22）進行管理。", "Telnet を無効にし、管理には SSH（ポート 22）を使用してください。", "Telnet을 비활성화하고 관리를 위해 SSH(포트 22)를 사용하세요."],
  "FTP enabled on router": ["路由器启用了 FTP", "路由器啟用了 FTP", "ルーターで FTP が有効です", "라우터에서 FTP가 활성화되어 있습니다"],
  "FTP transmits credentials in cleartext.": ["FTP 以明文传输凭据。", "FTP 以明文傳輸憑證。", "FTP は認証情報を平文で送信します。", "FTP는 자격 증명을 평문으로 전송합니다."],
  "Disable FTP if not needed. Use SFTP/SCP instead.": ["如非必要请禁用 FTP，改用 SFTP/SCP。", "如非必要請停用 FTP，改用 SFTP/SCP。", "不要でない場合は FTP を無効にし、代わりに SFTP/SCP を使用してください。", "필요하지 않으면 FTP를 비활성화하고 SFTP/SCP를 대신 사용하세요."],
  "Alternative HTTP port open on router": ["路由器开放了备用 HTTP 端口", "路由器開放了備用 HTTP 連接埠", "ルーターで代替 HTTP ポートが開いています", "라우터에서 대체 HTTP 포트가 열려 있습니다"],
  "Verify this service is intentional and secured.": ["请确认该服务是有意开启并已妥善保护。", "請確認該服務是有意開啟並已妥善保護。", "このサービスが意図的かつ保護されていることを確認してください。", "이 서비스가 의도적이고 보호되고 있는지 확인하세요."],
  "RDP exposed on router": ["路由器暴露了 RDP", "路由器暴露了 RDP", "ルーターで RDP が公開されています", "라우터에서 RDP가 노출되어 있습니다"],
  "Remote Desktop Protocol is exposed. This is unusual for routers and may indicate a compromised device.": ["远程桌面协议（RDP）已暴露。这对路由器并不常见，可能表示设备已被入侵。", "遠端桌面通訊協定（RDP）已暴露。這對路由器並不常見，可能表示裝置已被入侵。", "リモートデスクトッププロトコルが公開されています。ルーターとしては異例で、端末が侵害された可能性があります。", "원격 데스크톱 프로토콜이 노출되어 있습니다. 라우터에서는 흔하지 않으며 기기가 침해되었을 수 있습니다."],
  "Investigate why RDP is running on the router.": ["请调查路由器上为何运行 RDP。", "請調查路由器上為何執行 RDP。", "ルーター上で RDP が動作している理由を調査してください。", "라우터에서 RDP가 실행 중인 이유를 조사하세요."],
  "Outdated SSH server on router": ["路由器 SSH 服务器版本过旧", "路由器 SSH 伺服器版本過舊", "ルーターの SSH サーバーが古いです", "라우터의 SSH 서버가 오래되었습니다"],
  "Update router firmware to get latest SSH server.": ["请更新路由器固件以获取最新的 SSH 服务器。", "請更新路由器韌體以取得最新的 SSH 伺服器。", "ルーターファームウェアを更新して最新の SSH サーバーを入手してください。", "최신 SSH 서버를 사용하려면 라우터 펌웨어를 업데이트하세요."],
  "UPnP/SSDP exposed on router": ["路由器暴露了 UPnP/SSDP", "路由器暴露了 UPnP/SSDP", "ルーターで UPnP/SSDP が公開されています", "라우터에서 UPnP/SSDP가 노출되어 있습니다"],
  "UPnP allows devices to automatically configure port forwarding. Malware can exploit this to open ports to the internet without your knowledge.": ["UPnP 允许设备自动配置端口转发。恶意软件可利用它在您不知情的情况下向互联网开放端口。", "UPnP 允許裝置自動設定連接埠轉送。惡意軟體可利用它在您不知情的情況下向網際網路開放連接埠。", "UPnP はデバイスがポート転送を自動設定できるようにします。マルウェアはこれを悪用し、ユーザーに知られずにインターネットへポートを開放できます。", "UPnP는 기기가 포트 포워딩을 자동 구성하도록 허용합니다. 악성코드가 이를 악용하여 사용자 모르게 인터넷에 포트를 열 수 있습니다."],
  "Disable UPnP on the router unless specifically needed.": ["除非确有需要，请禁用路由器的 UPnP。", "除非確有需要，請停用路由器的 UPnP。", "特別な必要がない限り、ルーターの UPnP を無効にしてください。", "특별히 필요하지 않으면 라우터의 UPnP를 비활성화하세요."],
  "Router DNS without hostname": ["路由器 DNS 未设置主机名", "路由器 DNS 未設定主機名稱", "ルーター DNS にホスト名がありません", "라우터 DNS에 호스트 이름이 없습니다"],
  "The router is running DNS but has no hostname set, which may indicate default configuration.": ["路由器正在运行 DNS 但未设置主机名，这可能表示仍为默认配置。", "路由器正在執行 DNS 但未設定主機名稱，這可能表示仍為預設設定。", "ルーターは DNS を実行していますがホスト名が設定されていません。デフォルト設定の可能性があります。", "라우터가 DNS를 실행 중이지만 호스트 이름이 설정되지 않았습니다. 기본 구성일 수 있습니다."],
  "Set a custom hostname on the router.": ["请为路由器设置自定义主机名。", "請為路由器設定自訂主機名稱。", "ルーターにカスタムホスト名を設定してください。", "라우터에 사용자 지정 호스트 이름을 설정하세요."],
  "Router web interface uses HTTP (not HTTPS)": ["路由器网页管理界面使用 HTTP（非 HTTPS）", "路由器網頁管理介面使用 HTTP（非 HTTPS）", "ルーターの Web 管理画面が HTTP（HTTPS ではない）を使用しています", "라우터 웹 관리 인터페이스가 HTTP(HTTPS 아님)를 사용합니다"],
  "The router's web management interface is accessible over unencrypted HTTP. Credentials can be intercepted on the local network.": ["路由器网页管理界面可通过未加密的 HTTP 访问，凭据可能在局域网中被截获。", "路由器網頁管理介面可透過未加密的 HTTP 存取，憑證可能在區域網路中被截獲。", "ルーターの Web 管理画面は暗号化されていない HTTP でアクセスできます。認証情報がローカルネットワークで傍受される可能性があります。", "라우터의 웹 관리 인터페이스가 암호화되지 않은 HTTP로 접근 가능합니다. 자격 증명이 로컬 네트워크에서 가로채질 수 있습니다."],
  "Enable HTTPS for the router's web interface if supported.": ["如支持，请为路由器网页界面启用 HTTPS。", "如支援，請為路由器網頁介面啟用 HTTPS。", "対応している場合は、ルーターの Web 画面で HTTPS を有効にしてください。", "지원되는 경우 라우터 웹 인터페이스에 HTTPS를 활성화하세요."],
  "SNMP exposed on router": ["路由器暴露了 SNMP", "路由器暴露了 SNMP", "ルーターで SNMP が公開されています", "라우터에서 SNMP가 노출되어 있습니다"],
  "SNMP can reveal detailed network configuration and device information. SNMPv1/v2c uses community strings (essentially passwords) sent in cleartext.": ["SNMP 可泄露详细的网络配置和设备信息。SNMPv1/v2c 使用明文发送的团体字符串（相当于密码）。", "SNMP 可洩漏詳細的網路設定與裝置資訊。SNMPv1/v2c 使用明文傳送的社群字串（相當於密碼）。", "SNMP は詳細なネットワーク設定やデバイス情報を漏洩する可能性があります。SNMPv1/v2c はコミュニティ文字列（実質的なパスワード）を平文で送信します。", "SNMP는 상세한 네트워크 구성과 기기 정보를 노출할 수 있습니다. SNMPv1/v2c는 커뮤니티 문자열(사실상 비밀번호)을 평문으로 전송합니다."],
  "Disable SNMP if not needed. If needed, use SNMPv3 with authentication.": ["如非必要请禁用 SNMP；如需使用，请启用带认证的 SNMPv3。", "如非必要請停用 SNMP；如需使用，請啟用含驗證的 SNMPv3。", "不要でない場合は SNMP を無効にし、必要な場合は認証付きの SNMPv3 を使用してください。", "필요하지 않으면 SNMP를 비활성화하고, 필요하면 인증을 사용하는 SNMPv3를 사용하세요."],
  "GoAhead webserver — often found on routers with default credentials": ["GoAhead Web 服务器——常见于使用默认凭据的路由器", "GoAhead Web 伺服器——常見於使用預設憑證的路由器", "GoAhead Web サーバー — デフォルト認証情報を使うルーターでよく見られます", "GoAhead 웹 서버 — 기본 자격 증명을 사용하는 라우터에서 흔히 발견됩니다"],
  "mini_httpd — older versions have known vulnerabilities": ["mini_httpd——旧版本存在已知漏洞", "mini_httpd——舊版本存在已知漏洞", "mini_httpd — 古いバージョンには既知の脆弱性があります", "mini_httpd — 이전 버전에는 알려진 취약점이 있습니다"],
  "thttpd — older versions have known buffer overflow vulnerabilities": ["thttpd——旧版本存在已知缓冲区溢出漏洞", "thttpd——舊版本存在已知緩衝區溢位漏洞", "thttpd — 古いバージョンには既知のバッファオーバーフロー脆弱性があります", "thttpd — 이전 버전에는 알려진 버퍼 오버플로 취약점이 있습니다"],
  "Lighttpd 1.4.35 — outdated version with known vulnerabilities": ["Lighttpd 1.4.35——版本过旧且存在已知漏洞", "Lighttpd 1.4.35——版本過舊且存在已知漏洞", "Lighttpd 1.4.35 — 古いバージョンで既知の脆弱性があります", "Lighttpd 1.4.35 — 오래된 버전이며 알려진 취약점이 있습니다"],
  "Apache 2.2 — end-of-life, multiple known vulnerabilities": ["Apache 2.2——已停止维护，存在多项已知漏洞", "Apache 2.2——已停止維護，存在多項已知漏洞", "Apache 2.2 — サポート終了、複数の既知の脆弱性があります", "Apache 2.2 — 지원 종료, 여러 알려진 취약점이 있습니다"],
  "Boa webserver — discontinued, multiple known vulnerabilities": ["Boa Web 服务器——已停止开发，存在多项已知漏洞", "Boa Web 伺服器——已停止開發，存在多項已知漏洞", "Boa Web サーバー — 開発終了、複数の既知の脆弱性があります", "Boa 웹 서버 — 개발 중단, 여러 알려진 취약점이 있습니다"],
  "Update router firmware to the latest version.": ["请将路由器固件更新到最新版本。", "請將路由器韌體更新到最新版本。", "ルーターファームウェアを最新バージョンに更新してください。", "라우터 펌웨어를 최신 버전으로 업데이트하세요."],
  "Router login page is accessible": ["路由器登录页面可访问", "路由器登入頁面可存取", "ルーターのログインページにアクセスできます", "라우터 로그인 페이지에 접근할 수 있습니다"],
  "Disable remote management and use HTTPS if available.": ["请禁用远程管理，并在可用时使用 HTTPS。", "請停用遠端管理，並在可用時使用 HTTPS。", "リモート管理を無効にし、可能であれば HTTPS を使用してください。", "원격 관리를 비활성화하고 가능하면 HTTPS를 사용하세요."],
  "WPS (Wi-Fi Protected Setup) detected": ["检测到 WPS（Wi-Fi 保护设置）", "偵測到 WPS（Wi-Fi 保護設定）", "WPS（Wi-Fi Protected Setup）が検出されました", "WPS(Wi-Fi Protected Setup)가 감지되었습니다"],
  "WPS PIN mode is vulnerable to brute-force attacks. An attacker can crack the PIN in hours.": ["WPS PIN 模式易受暴力破解攻击，攻击者可在数小时内破解 PIN。", "WPS PIN 模式易受暴力破解攻擊，攻擊者可在數小時內破解 PIN。", "WPS PIN モードはブルートフォース攻撃に脆弱で、攻撃者は数時間で PIN を解読できます。", "WPS PIN 모드는 무차별 대입 공격에 취약하며 공격자가 몇 시간 내에 PIN을 해독할 수 있습니다."],
  "Disable WPS on the router.": ["请禁用路由器的 WPS。", "請停用路由器的 WPS。", "ルーターの WPS を無効にしてください。", "라우터의 WPS를 비활성화하세요."],
  "Multiple management services are accessible. If remote management is enabled, this dramatically increases attack surface.": ["多个管理服务可被访问。若启用了远程管理，将大幅增加攻击面。", "多個管理服務可被存取。若啟用了遠端管理，將大幅增加攻擊面。", "複数の管理サービスにアクセスできます。リモート管理が有効な場合、攻撃対象が大幅に広がります。", "여러 관리 서비스에 접근할 수 있습니다. 원격 관리가 활성화되어 있으면 공격 표면이 크게 증가합니다."],
  "Disable remote management on the router. Use VPN for remote access.": ["请禁用路由器的远程管理，远程访问请使用 VPN。", "請停用路由器的遠端管理，遠端存取請使用 VPN。", "ルーターのリモート管理を無効にし、リモートアクセスには VPN を使用してください。", "라우터의 원격 관리를 비활성화하고 원격 접속에는 VPN을 사용하세요."],
  "UPnP + HTTP management combo detected": ["检测到 UPnP + HTTP 管理组合", "偵測到 UPnP + HTTP 管理組合", "UPnP + HTTP 管理の組み合わせが検出されました", "UPnP + HTTP 관리 조합이 감지되었습니다"],
  "Both UPnP and HTTP management are active. UPnP can be used to forward ports to the management interface.": ["UPnP 与 HTTP 管理均处于启用状态。UPnP 可被用于将端口转发到管理界面。", "UPnP 與 HTTP 管理皆處於啟用狀態。UPnP 可被用於將連接埠轉送到管理介面。", "UPnP と HTTP 管理の両方が有効です。UPnP を悪用して管理画面へポートを転送できます。", "UPnP와 HTTP 관리가 모두 활성화되어 있습니다. UPnP를 이용해 관리 인터페이스로 포트를 포워딩할 수 있습니다."],
  "Disable UPnP and use manual port forwarding if needed.": ["请禁用 UPnP，必要时使用手动端口转发。", "請停用 UPnP，必要時使用手動連接埠轉送。", "UPnP を無効にし、必要に応じて手動ポート転送を使用してください。", "UPnP를 비활성화하고 필요하면 수동 포트 포워딩을 사용하세요."],
  "Telnet disabled": ["已禁用 Telnet", "已停用 Telnet", "Telnet 無効", "Telnet 비활성화됨"],
  "Telnet is enabled — credentials transmitted in cleartext": ["已启用 Telnet——凭据以明文传输", "已啟用 Telnet——憑證以明文傳輸", "Telnet が有効 — 認証情報が平文で送信されます", "Telnet 활성화됨 — 자격 증명이 평문으로 전송됩니다"],
  "Telnet is disabled": ["未启用 Telnet", "未啟用 Telnet", "Telnet は無効です", "Telnet이 비활성화되어 있습니다"],
  "FTP disabled": ["已禁用 FTP", "已停用 FTP", "FTP 無効", "FTP 비활성화됨"],
  "FTP is enabled — credentials transmitted in cleartext": ["已启用 FTP——凭据以明文传输", "已啟用 FTP——憑證以明文傳輸", "FTP が有効 — 認証情報が平文で送信されます", "FTP 활성화됨 — 자격 증명이 평문으로 전송됩니다"],
  "FTP is disabled": ["未启用 FTP", "未啟用 FTP", "FTP は無効です", "FTP가 비활성화되어 있습니다"],
  "UPnP disabled": ["已禁用 UPnP", "已停用 UPnP", "UPnP 無効", "UPnP 비활성화됨"],
  "UPnP is exposed — allows automatic port forwarding by any device": ["暴露了 UPnP——允许任意设备自动配置端口转发", "暴露了 UPnP——允許任意裝置自動設定連接埠轉送", "UPnP が公開 — 任意のデバイスが自動でポート転送を設定できます", "UPnP 노출됨 — 모든 기기가 자동으로 포트 포워딩을 구성할 수 있습니다"],
  "UPnP is not exposed": ["未暴露 UPnP", "未暴露 UPnP", "UPnP は公開されていません", "UPnP가 노출되지 않았습니다"],
  "SNMP secured": ["SNMP 已保护", "SNMP 已保護", "SNMP 保護済み", "SNMP 보안됨"],
  "SNMP is exposed — can reveal network config, v1/v2c uses cleartext strings": ["暴露了 SNMP——可泄露网络配置，v1/v2c 使用明文团体字符串", "暴露了 SNMP——可洩漏網路設定，v1/v2c 使用明文社群字串", "SNMP が公開 — ネットワーク設定を漏洩し、v1/v2c は平文の文字列を使用します", "SNMP 노출됨 — 네트워크 구성을 노출하고 v1/v2c는 평문 문자열을 사용합니다"],
  "SNMP is not exposed": ["未暴露 SNMP", "未暴露 SNMP", "SNMP は公開されていません", "SNMP가 노출되지 않았습니다"],
  "No RDP exposed": ["未暴露 RDP", "未暴露 RDP", "RDP は公開されていません", "RDP가 노출되지 않음"],
  "RDP is exposed on router — unusual and may indicate compromise": ["路由器暴露了 RDP——较为异常，可能表示已被入侵", "路由器暴露了 RDP——較為異常，可能表示已被入侵", "ルーターで RDP が公開 — 異例で侵害の可能性があります", "라우터에서 RDP 노출됨 — 비정상적이며 침해를 의미할 수 있습니다"],
  "RDP is not exposed": ["未暴露 RDP", "未暴露 RDP", "RDP は公開されていません", "RDP가 노출되지 않았습니다"],
  "HTTPS management": ["HTTPS 管理", "HTTPS 管理", "HTTPS 管理", "HTTPS 관리"],
  "Web management uses HTTP (unencrypted) — credentials can be intercepted": ["网页管理使用 HTTP（未加密）——凭据可能被截获", "網頁管理使用 HTTP（未加密）——憑證可能被截獲", "Web 管理が HTTP（暗号化なし）を使用 — 認証情報が傍受される可能性があります", "웹 관리가 HTTP(암호화되지 않음)를 사용 — 자격 증명이 가로채질 수 있습니다"],
  "Web management uses HTTPS or is not exposed": ["网页管理使用 HTTPS 或未暴露", "網頁管理使用 HTTPS 或未暴露", "Web 管理は HTTPS を使用しているか公開されていません", "웹 관리가 HTTPS를 사용하거나 노출되지 않았습니다"],
  "SSH up to date": ["SSH 已更新", "SSH 已更新", "SSH 最新", "SSH 최신"],
  "SSH server version is outdated": ["SSH 服务器版本过旧", "SSH 伺服器版本過舊", "SSH サーバーのバージョンが古いです", "SSH 서버 버전이 오래되었습니다"],
  "SSH server version is current": ["SSH 服务器版本为最新", "SSH 伺服器版本為最新", "SSH サーバーのバージョンは最新です", "SSH 서버 버전이 최신입니다"],
  "Router configured": ["路由器已配置", "路由器已設定", "ルーター設定済み", "라우터 구성됨"],
  "Router DNS is running with default hostname": ["路由器 DNS 使用默认主机名运行", "路由器 DNS 使用預設主機名稱執行", "ルーター DNS がデフォルトのホスト名で動作しています", "라우터 DNS가 기본 호스트 이름으로 실행 중입니다"],
  "Router is properly configured": ["路由器配置正确", "路由器設定正確", "ルーターは適切に設定されています", "라우터가 올바르게 구성되었습니다"],
  "HTTP Proxy": ["HTTP 代理", "HTTP 代理", "HTTP プロキシ", "HTTP 프록시"],
  "HTTPS Alt": ["HTTPS 备用", "HTTPS 備用", "HTTPS 代替", "HTTPS 대체"],
  "RTSP": ["RTSP", "RTSP", "RTSP", "RTSP"],
  "RTSP (alt)": ["RTSP（备用）", "RTSP（備用）", "RTSP（代替）", "RTSP(대체)"],
  "HTTP (possible ONVIF)": ["HTTP（可能为 ONVIF）", "HTTP（可能為 ONVIF）", "HTTP（ONVIF の可能性）", "HTTP(ONVIF 가능성)"],
  "Dahua proprietary": ["大华私有协议", "大華私有協定", "Dahua 独自プロトコル", "Dahua 독자 프로토콜"],
  "Dahua video": ["大华视频", "大華視訊", "Dahua ビデオ", "Dahua 비디오"],
  "Hikvision SDK": ["海康威视 SDK", "海康威視 SDK", "Hikvision SDK", "Hikvision SDK"],
  "Hikvision ISAPI": ["海康威视 ISAPI", "海康威視 ISAPI", "Hikvision ISAPI", "Hikvision ISAPI"],
  "Device classified as camera by fingerprinting": ["设备已通过指纹识别归类为摄像头", "裝置已透過指紋識別歸類為攝影機", "フィンガープリントによりカメラとして分類されたデバイス", "지문 인식으로 카메라로 분류된 기기"],
  "Camera": ["摄像头", "攝影機", "カメラ", "카메라"],
  "Hidden Network": ["隐藏网络", "隱藏網路", "隠しネットワーク", "숨겨진 네트워크"],
  "Unknown Device": ["未知设备", "未知裝置", "不明なデバイス", "알 수 없는 기기"],
  "Evil Twin": ["仿冒热点", "偽冒熱點", "悪意のあるツイン AP", "사악한 쌍둥이 AP"],
  "Potential IP Camera Detected": ["检测到潜在 IP 摄像头", "偵測到潛在 IP 攝影機", "潜在的な IP カメラを検出しました", "잠재적 IP 카메라가 감지되었습니다"],
  "Hidden WiFi Network Detected": ["检测到隐藏 WiFi 网络", "偵測到隱藏 WiFi 網路", "隠し WiFi ネットワークを検出しました", "숨겨진 WiFi 네트워크가 감지되었습니다"],
  "Unidentified Device with Open Ports": ["存在开放端口的未识别设备", "存在開放連接埠的未識別裝置", "ポートが開いている未識別デバイス", "열린 포트가 있는 미확인 기기"],
  "RTSP port open": ["RTSP 端口开放", "RTSP 連接埠開放", "RTSP ポートが開いています", "RTSP 포트 열림"],
  "camera vendor/name match": ["摄像头厂商/名称匹配", "攝影機廠商/名稱相符", "カメラベンダー/名前に一致", "카메라 제조사/이름 일치"],
  "Unknown device": ["未知设备", "未知裝置", "不明なデバイス", "알 수 없는 기기"],
  "unknown": ["\u672a\u77e5", "\u672a\u77e5", "\u4e0d\u660e", "\uc54c \uc218 \uc5c6\uc74c"],
  "Unknown": ["未知", "未知", "不明", "알 수 없음"],
  "unknown MAC": ["未知 MAC", "未知 MAC", "不明な MAC", "알 수 없는 MAC"],
  "@routerAltHttpDesc": ["端口 {{port}} 处于开放状态，可能表示存在次要的网页管理界面或代理服务。", "連接埠 {{port}} 處於開放狀態，可能表示存在次要的網頁管理介面或代理服務。", "ポート {{port}} が開いています。副次の Web 管理画面やプロキシサービスを示している可能性があります。", "포트 {{port}}이(가) 열려 있습니다. 보조 웹 관리 인터페이스나 프록시 서비스를 나타낼 수 있습니다."],
  "@routerOutdatedSshDesc": ["SSH 服务器横幅显示为旧版本：{{banner}}", "SSH 伺服器橫幅顯示為舊版本：{{banner}}", "SSH サーバーのバナーが古いバージョンを示しています：{{banner}}", "SSH 서버 배너가 오래된 버전을 나타냅니다: {{banner}}"],
  "@routerVulnWebTitle": ["可能存在漏洞的 Web 服务器：{{server}}", "可能存在漏洞的 Web 伺服器：{{server}}", "脆弱性の可能性がある Web サーバー：{{server}}", "취약할 가능성이 있는 웹 서버: {{server}}"],
  "@routerRouterLoginDesc": ["路由器网页界面标题为“{{title}}”。此页面不应从网络外部访问。", "路由器網頁介面標題為「{{title}}」。此頁面不應從網路外部存取。", "ルーターの Web 画面タイトル：'{{title}}'。このページはネットワーク外部からアクセスできるべきではありません。", "라우터 웹 인터페이스 제목: '{{title}}'. 이 페이지는 네트워크 외부에서 접근할 수 없어야 합니다."],
  "@routerMultiMgmtTitle": ["暴露了多个管理端口：{{ports}}", "暴露了多個管理連接埠：{{ports}}", "複数の管理ポートが公開されています：{{ports}}", "여러 관리 포트가 노출됨: {{ports}}"],
  "@cameraOui": ["已知摄像头厂商 OUI：{{oui}}", "已知攝影機廠商 OUI：{{oui}}", "既知のカメラベンダー OUI：{{oui}}", "알려진 카메라 제조사 OUI: {{oui}}"],
  "@cameraPort": ["摄像头端口 {{port}} 开放（{{desc}}）", "攝影機連接埠 {{port}} 開放（{{desc}}）", "カメラポート {{port}} が開いています（{{desc}}）", "카메라 포트 {{port}} 열림({{desc}})"],
  "@cameraBanner": ["横幅包含“{{keyword}}”：{{banner}}", "橫幅包含「{{keyword}}」：{{banner}}", "バナーに '{{keyword}}' が含まれています：{{banner}}", "배너에 '{{keyword}}' 포함: {{banner}}"],
  "@cameraVendor": ["摄像头厂商：{{vendor}}", "攝影機廠商：{{vendor}}", "カメラベンダー：{{vendor}}", "카메라 제조사: {{vendor}}"],
  "@privacyCameraDesc": ["{{hostname}}（{{ip}}）——{{reason}}", "{{hostname}}（{{ip}}）——{{reason}}", "{{hostname}} ({{ip}}) — {{reason}}", "{{hostname}} ({{ip}}) — {{reason}}"],
  "@privacyHiddenDesc": ["BSSID：{{bssid}}（{{freq}} MHz，{{enc}}）", "BSSID：{{bssid}}（{{freq}} MHz，{{enc}}）", "BSSID：{{bssid}}（{{freq}} MHz、{{enc}}）", "BSSID: {{bssid}} ({{freq}} MHz, {{enc}})"],
  "@privacyUnknownDesc": ["{{ip}}——端口：{{ports}}", "{{ip}}——連接埠：{{ports}}", "{{ip}} — ポート：{{ports}}", "{{ip}} — 포트: {{ports}}"],
  "@privacyEvilTwinTitle": ["潜在仿冒热点：\"{{ssid}}\"", "潛在偽冒熱點：\"{{ssid}}\"", "悪意のあるツイン AP の可能性：\"{{ssid}}\"", "잠재적 사악한 쌍둥이 AP: \"{{ssid}}\""],
  "@privacyEvilTwinDesc": ["检测到 {{count}} 个来自不同厂商的 AP：{{list}}", "偵測到 {{count}} 個來自不同廠商的 AP：{{list}}", "異なるベンダーの AP が {{count}} 台検出されました：{{list}}", "서로 다른 제조사의 AP {{count}}개가 감지되었습니다: {{list}}"],
  "@timelineDeviceOnline": ["{{name}} ({{ip}}) 已上线", "{{name}} ({{ip}}) 已上線", "{{name}} ({{ip}}) がオンラインになりました", "{{name}} ({{ip}}) 온라인"],
  "@timelineDeviceOffline": ["{{name}} ({{ip}}) 已离线", "{{name}} ({{ip}}) 已離線", "{{name}} ({{ip}}) がオフラインになりました", "{{name}} ({{ip}}) 오프라인"],
  "@timelineNewDevice": ["新设备：{{name}} ({{ip}}) [{{mac}}]", "新裝置：{{name}} ({{ip}}) [{{mac}}]", "新しいデバイス：{{name}} ({{ip}}) [{{mac}}]", "새 기기: {{name}} ({{ip}}) [{{mac}}]"],
  "@timelineLatencySpike": ["{{ip}} 延迟飙升：{{rtt}}ms", "{{ip}} 延遲飆升：{{rtt}}ms", "{{ip}} の遅延スパイク：{{rtt}}ms", "{{ip}} 지연 급증: {{rtt}}ms"],
  "@timelineInternetDown": ["网络连接中断", "網路連線中斷", "インターネット接続が切断されました", "인터넷 연결이 끊어졌습니다"],
  "@timelineInternetUp": ["网络连接恢复", "網路連線恢復", "インターネット接続が復旧しました", "인터넷 연결이 복구되었습니다"],
  "@timelineAutoBlock": ["已自动阻止新设备：{{name}} ({{ip}})", "已自動封鎖新裝置：{{name}} ({{ip}})", "新しいデバイスを自動ブロックしました：{{name}} ({{ip}})", "새 기기를 자동 차단함: {{name}} ({{ip}})"],
  "@timelineDailyLimit": ["已达到每日使用时限（{{mins}} 分钟）", "已達到每日使用時限（{{mins}} 分鐘）", "1 日の利用制限時間（{{mins}} 分）に達しました", "일일 사용 시간 제한({{mins}}분)에 도달했습니다"],
  "@timelineAutoSpeedTest": ["↓{{down}} ↑{{up}} Mbps，延迟 {{ping}}ms", "↓{{down}} ↑{{up}} Mbps，延遲 {{ping}}ms", "↓{{down}} ↑{{up}} Mbps、ping {{ping}}ms", "↓{{down}} ↑{{up}} Mbps, 핑 {{ping}}ms"],
};

function normalize(s: string): string {
  return s.replace(/\s+/g, " ").trim();
}

function interpolate(template: string, params?: Record<string, string | number>): string {
  if (!params) return template;
  let out = template;
  for (const [key, value] of Object.entries(params)) {
    out = out.replace(new RegExp(`\\{\\{${key}\\}\\}`, "g"), String(value));
  }
  return out;
}

function tr(
  locale: string,
  key: string,
  params?: Record<string, string | number>,
  fallback?: string,
): string {
  const fallbackText = fallback ?? key;
  const idx = LOCALE_INDEX[locale as BackendLocale];
  if (idx === undefined) return interpolate(fallbackText, params);
  const entry = MESSAGES[normalize(key)];
  if (!entry) return interpolate(fallbackText, params);
  return interpolate(entry[idx], params);
}

function translateSource(locale: string, source: string): string {
  const entry = MESSAGES[normalize(source)];
  if (!entry) return source;
  const idx = LOCALE_INDEX[locale as BackendLocale];
  return idx === undefined ? source : entry[idx];
}

function isBackendLocale(locale: string): locale is BackendLocale {
  return locale === "zh-CN" || locale === "zh-TW" || locale === "ja" || locale === "ko";
}

export function localizeSecurityFinding(f: SecurityFinding, locale: string): SecurityFinding {
  if (!isBackendLocale(locale)) return f;
  return {
    ...f,
    title: translateSource(locale, f.title),
    description: translateSource(locale, f.description),
    recommendation: translateSource(locale, f.recommendation),
  };
}

export function localizeRouterVuln(v: RouterVulnFinding, locale: string): RouterVulnFinding {
  if (!isBackendLocale(locale)) return v;

  let title = translateSource(locale, v.title);
  if (title === v.title) {
    const webServer = normalize(v.title).match(/^Potentially vulnerable web server: (.+)$/);
    if (webServer) {
      title = tr(locale, "@routerVulnWebTitle", { server: webServer[1] }, v.title);
    } else {
      const multi = normalize(v.title).match(/^Multiple management ports exposed: (.+)$/);
      if (multi) {
        const ports = multi[1].split(", ").map((name) => translateSource(locale, name)).join(", ");
      title = tr(locale, "@routerMultiMgmtTitle", { ports }, v.title);
      }
    }
  }

  let description = translateSource(locale, v.description);
  if (description === v.description) {
    const src = normalize(v.description);
    let m = src.match(/^Port (\d+) is open, which may indicate a secondary web management interface or proxy service\.$/);
    if (m) {
      description = tr(locale, "@routerAltHttpDesc", { port: m[1] }, v.description);
    } else if ((m = src.match(/^SSH server banner indicates an old version: (.*)$/))) {
      description = tr(locale, "@routerOutdatedSshDesc", { banner: m[1] }, v.description);
    } else if ((m = src.match(/^Router web interface title: '(.*)'\. This page should not be accessible from outside the network\.$/))) {
      description = tr(locale, "@routerRouterLoginDesc", { title: m[1] }, v.description);
    }
  }

  return {
    ...v,
    title,
    description,
    recommendation: translateSource(locale, v.recommendation),
  };
}

export function localizeRouterCheck(c: RouterCheck, locale: string): RouterCheck {
  if (!isBackendLocale(locale)) return c;
  return {
    ...c,
    name: translateSource(locale, c.name),
    description: translateSource(locale, c.description),
  };
}

export function localizeCameraReason(reason: string, locale: string): string {
  if (!isBackendLocale(locale)) return reason;
  const src = normalize(reason);
  let m = src.match(/^Known camera vendor OUI: (.+)$/);
  if (m) return tr(locale, "@cameraOui", { oui: m[1] }, reason);
  m = src.match(/^Camera port (\d+) open \((.+)\)$/);
  if (m) {
    const desc = translateSource(locale, m[2]);
    return tr(locale, "@cameraPort", { port: m[1], desc }, reason);
  }
  m = src.match(/^Banner contains '(.*?)': (.*)$/);
  if (m) return tr(locale, "@cameraBanner", { keyword: m[1], banner: m[2] }, reason);
  m = src.match(/^Camera vendor: (.+)$/);
  if (m) return tr(locale, "@cameraVendor", { vendor: m[1] }, reason);
  return translateSource(locale, reason);
}

export function localizeCameraFinding(f: CameraFinding, locale: string): CameraFinding {
  if (!isBackendLocale(locale)) return f;
  return { ...f, reasons: f.reasons.map((r) => localizeCameraReason(r, locale)) };
}

export function localizePrivacyFinding(f: PrivacyFinding, locale: string): PrivacyFinding {
  if (!isBackendLocale(locale)) return f;

  let title = translateSource(locale, f.title);
  if (title === f.title) {
    const evil = normalize(f.title).match(/^Potential Evil Twin: "(.*)"$/);
    if (evil) title = tr(locale, "@privacyEvilTwinTitle", { ssid: evil[1] }, f.title);
  }

  let description = translateSource(locale, f.description);
  if (description === f.description) {
    const src = normalize(f.description);
    let m = src.match(/^(.*) \(([^)]+)\) — (RTSP port open|camera vendor\/name match)$/);
    if (m) {
      description = tr(
        locale,
        "@privacyCameraDesc",
        { hostname: translateSource(locale, m[1]), ip: m[2], reason: translateSource(locale, m[3]) },
        f.description,
      );
    } else if ((m = src.match(/^BSSID: (.*?) \(([^)]+) MHz, (.*)\)$/))) {
      description = tr(locale, "@privacyHiddenDesc", { bssid: m[1], freq: m[2], enc: m[3] }, f.description);
    } else if ((m = src.match(/^(.*) — ports: (.*)$/))) {
      description = tr(locale, "@privacyUnknownDesc", { ip: m[1], ports: m[2] }, f.description);
    } else if ((m = src.match(/^(\d+) APs with different vendors detected: (.*)$/))) {
      description = tr(locale, "@privacyEvilTwinDesc", { count: m[1], list: m[2] }, f.description);
    }
  }

  return { ...f, category: translateSource(locale, f.category), title, description };
}

function localizeName(locale: string, name: string): string {
  return translateSource(locale, name);
}

export function localizeTimelineDetail(
  _eventType: string,
  detail: string | null,
  locale: string,
): string | null {
  if (!detail || !isBackendLocale(locale)) return detail;
  const src = normalize(detail);
  let m = src.match(/^(.*) \(([^)]+)\) came online$/);
  if (m) {
    return tr(locale, "@timelineDeviceOnline", { name: localizeName(locale, m[1]), ip: m[2] }, detail);
  }
  m = src.match(/^(.*) \(([^)]+)\) went offline$/);
  if (m) {
    return tr(locale, "@timelineDeviceOffline", { name: localizeName(locale, m[1]), ip: m[2] }, detail);
  }
  m = src.match(/^New device: (.*) \(([^)]+)\) \[([^\]]*)\]$/);
  if (m) {
    return tr(
      locale,
      "@timelineNewDevice",
      { name: localizeName(locale, m[1]), ip: m[2], mac: localizeName(locale, m[3]) },
      detail,
    );
  }
  m = src.match(/^Latency spike on ([^:]+): ([\d.]+)ms$/);
  if (m) {
    return tr(locale, "@timelineLatencySpike", { ip: m[1], rtt: m[2] }, detail);
  }
  if (src === "Internet connection lost") return tr(locale, "@timelineInternetDown", undefined, detail);
  if (src === "Internet connection restored") return tr(locale, "@timelineInternetUp", undefined, detail);
  m = src.match(/^Auto-blocked new device: (.*) \(([^)]+)\)$/);
  if (m) {
    return tr(locale, "@timelineAutoBlock", { name: localizeName(locale, m[1]), ip: m[2] }, detail);
  }
  m = src.match(/^Daily time limit reached \((\d+) min\)$/);
  if (m) {
    return tr(locale, "@timelineDailyLimit", { mins: m[1] }, detail);
  }
  m = src.match(/^↓([\d.]+) ↑([\d.]+) Mbps, ping (\d+)ms$/);
  if (m) {
    return tr(locale, "@timelineAutoSpeedTest", { down: m[1], up: m[2], ping: m[3] }, detail);
  }
  return detail;
}
