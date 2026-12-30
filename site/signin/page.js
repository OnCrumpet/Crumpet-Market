// The words of Crumpet Market's sign-in page in its twelve languages, and the little that
// joins the page to seal.js: read what came after "#", show the two steps, and on
// "Send" seal the code and go on to the TV. Opened without anything after "#", it asks for
// the code the TV shows beside the picture to scan.

'use strict';

// In order: the title, the opening line, step one, its button, what the store shows
// afterwards, step two, what the box is for, the button, "that is not the address",
// "this page was not opened from your TV", and what happens to what is pasted. Those are
// GOG's: {S} is the store's name, {C} what its address has in it. Then what differs: Epic's
// ending, step two, box and mistake; Amazon's ending and box; and for a code that is typed:
// the title, what to do, the box, its button, "that is not the code", and the opening line.
const WORDS = {
 "en": [
  "Sign in to {S} for your TV",
  "Crumpet Market on your TV asked for this. Go on only if you scanned this code from your own TV's screen just now. Two steps:",
  "1. Sign in to {S}",
  "Open {S}'s sign-in",
  "When you have signed in, {S} shows an empty page. Copy that page's address, come back here and paste it below.",
  "2. Paste the address",
  "Paste the address of {S}'s empty page",
  "Send to the TV",
  "That is not the address {S}'s sign-in ends at. It has “{C}” in it.",
  "This page was not opened from the code on your TV, or the code is from too long ago. Scan it again.",
  "Nothing you paste is sent to this page's server. It is sealed in your browser with a key that was shown only in the code on your TV's screen, then handed to your TV on your home network.",
  "When you have signed in, Epic shows a page with a few lines of text. Copy all of it, come back here and paste it below.",
  "2. Paste the text",
  "Paste the text of Epic's page",
  "That is not the text Epic's sign-in ends with. It has “authorizationCode” in it.",
  "When you have signed in, Amazon shows its front page. Copy that page's address, come back here and paste it below.",
  "Paste the address of Amazon's page",
  "Sign in for your TV",
  "Enter the code shown on your TV, next to the picture to scan.",
  "The code on your TV",
  "Go on",
  "That is not the code. It is 16 letters and numbers: compare each one with your TV.",
  "Crumpet Market on your TV asked for this. Go on only if you typed the code from your own TV's screen just now. Two steps:"
 ],
 "es": [
  "Inicia sesión en {S} para tu televisor",
  "Crumpet Market, en tu televisor, lo ha pedido. Continúa solo si acabas de escanear este código en la pantalla de tu propio televisor. Dos pasos:",
  "1. Inicia sesión en {S}",
  "Abrir el inicio de sesión de {S}",
  "Cuando hayas iniciado sesión, {S} muestra una página vacía. Copia la dirección de esa página, vuelve aquí y pégala abajo.",
  "2. Pega la dirección",
  "Pega la dirección de la página vacía de {S}",
  "Enviar al televisor",
  "Esa no es la dirección en la que termina el inicio de sesión de {S}. Contiene «{C}».",
  "Esta página no se abrió desde el código de tu televisor, o el código es de hace demasiado tiempo. Escanéalo de nuevo.",
  "Nada de lo que pegues se envía al servidor de esta página. Se sella en tu navegador con una clave que solo se mostró en el código de la pantalla de tu televisor y luego se entrega a tu televisor en tu red doméstica.",
  "Cuando hayas iniciado sesión, Epic muestra una página con unas líneas de texto. Cópialo todo, vuelve aquí y pégalo abajo.",
  "2. Pega el texto",
  "Pega el texto de la página de Epic",
  "Ese no es el texto con el que termina el inicio de sesión de Epic. Contiene «authorizationCode».",
  "Cuando hayas iniciado sesión, Amazon muestra su página principal. Copia la dirección de esa página, vuelve aquí y pégala abajo.",
  "Pega la dirección de la página de Amazon",
  "Inicia sesión para tu televisor",
  "Escribe el código que muestra tu televisor, junto a la imagen para escanear.",
  "El código de tu televisor",
  "Continuar",
  "Ese no es el código. Son 16 letras y números: compáralos uno a uno con tu televisor.",
  "Crumpet Market, en tu televisor, lo ha pedido. Continúa solo si acabas de escribir el código de la pantalla de tu propio televisor. Dos pasos:"
 ],
 "fr": [
  "Connectez-vous à {S} pour votre téléviseur",
  "Crumpet Market, sur votre téléviseur, l'a demandé. Ne continuez que si vous venez de scanner ce code sur l'écran de votre propre téléviseur. Deux étapes :",
  "1. Connectez-vous à {S}",
  "Ouvrir la connexion à {S}",
  "Une fois connecté, {S} affiche une page vide. Copiez l'adresse de cette page, revenez ici et collez-la ci-dessous.",
  "2. Collez l'adresse",
  "Collez l'adresse de la page vide de {S}",
  "Envoyer au téléviseur",
  "Ce n'est pas l'adresse sur laquelle se termine la connexion à {S}. Elle contient « {C} ».",
  "Cette page n'a pas été ouverte depuis le code de votre téléviseur, ou le code est trop ancien. Scannez-le à nouveau.",
  "Rien de ce que vous collez n'est envoyé au serveur de cette page. C'est scellé dans votre navigateur avec une clé qui n'a été montrée que dans le code affiché sur votre téléviseur, puis remis à votre téléviseur sur votre réseau domestique.",
  "Une fois connecté, Epic affiche une page avec quelques lignes de texte. Copiez tout, revenez ici et collez-le ci-dessous.",
  "2. Collez le texte",
  "Collez le texte de la page d'Epic",
  "Ce n'est pas le texte sur lequel se termine la connexion à Epic. Il contient « authorizationCode ».",
  "Une fois connecté, Amazon affiche sa page d'accueil. Copiez l'adresse de cette page, revenez ici et collez-la ci-dessous.",
  "Collez l'adresse de la page d'Amazon",
  "Connectez-vous pour votre téléviseur",
  "Saisissez le code affiché sur votre téléviseur, à côté de l'image à scanner.",
  "Le code de votre téléviseur",
  "Continuer",
  "Ce n'est pas le code. Il compte 16 lettres et chiffres : comparez-les un à un avec votre téléviseur.",
  "Crumpet Market, sur votre téléviseur, l'a demandé. Ne continuez que si vous venez de saisir le code affiché sur l'écran de votre propre téléviseur. Deux étapes :"
 ],
 "de": [
  "Bei {S} für deinen Fernseher anmelden",
  "Crumpet Market auf deinem Fernseher hat darum gebeten. Mach nur weiter, wenn du diesen Code gerade eben vom Bildschirm deines eigenen Fernsehers gescannt hast. Zwei Schritte:",
  "1. Bei {S} anmelden",
  "{S}-Anmeldung öffnen",
  "Nach der Anmeldung zeigt {S} eine leere Seite. Kopiere die Adresse dieser Seite, komm hierher zurück und füge sie unten ein.",
  "2. Adresse einfügen",
  "Adresse der leeren {S}-Seite einfügen",
  "An den Fernseher senden",
  "Das ist nicht die Adresse, bei der die {S}-Anmeldung endet. Sie enthält „{C}“.",
  "Diese Seite wurde nicht über den Code auf deinem Fernseher geöffnet, oder der Code ist zu alt. Scanne ihn erneut.",
  "Nichts, was du einfügst, wird an den Server dieser Seite gesendet. Es wird in deinem Browser mit einem Schlüssel versiegelt, der nur im Code auf dem Bildschirm deines Fernsehers zu sehen war, und dann in deinem Heimnetz an deinen Fernseher übergeben.",
  "Nach der Anmeldung zeigt Epic eine Seite mit ein paar Zeilen Text. Kopiere alles, komm hierher zurück und füge es unten ein.",
  "2. Text einfügen",
  "Text der Epic-Seite einfügen",
  "Das ist nicht der Text, mit dem die Epic-Anmeldung endet. Er enthält „authorizationCode“.",
  "Nach der Anmeldung zeigt Amazon seine Startseite. Kopiere die Adresse dieser Seite, komm hierher zurück und füge sie unten ein.",
  "Adresse der Amazon-Seite einfügen",
  "Für deinen Fernseher anmelden",
  "Gib den Code ein, der auf deinem Fernseher neben dem Bild zum Scannen steht.",
  "Der Code auf deinem Fernseher",
  "Weiter",
  "Das ist nicht der Code. Er hat 16 Buchstaben und Ziffern: Vergleiche jede einzelne mit deinem Fernseher.",
  "Crumpet Market auf deinem Fernseher hat darum gebeten. Mach nur weiter, wenn du den Code gerade eben vom Bildschirm deines eigenen Fernsehers abgetippt hast. Zwei Schritte:"
 ],
 "pt": [
  "Inicie sessão no {S} para a sua TV",
  "O Crumpet Market na sua TV pediu isto. Continue apenas se acabou de ler este código no ecrã da sua própria TV. Dois passos:",
  "1. Inicie sessão no {S}",
  "Abrir o início de sessão do {S}",
  "Depois de iniciar sessão, o {S} mostra uma página vazia. Copie o endereço dessa página, volte aqui e cole-o abaixo.",
  "2. Cole o endereço",
  "Cole o endereço da página vazia do {S}",
  "Enviar para a TV",
  "Esse não é o endereço em que termina o início de sessão do {S}. Contém «{C}».",
  "Esta página não foi aberta a partir do código na sua TV, ou o código é demasiado antigo. Leia-o novamente.",
  "Nada do que colar é enviado para o servidor desta página. É selado no seu navegador com uma chave que só foi mostrada no código no ecrã da sua TV e depois entregue à sua TV na sua rede doméstica.",
  "Depois de iniciar sessão, a Epic mostra uma página com algumas linhas de texto. Copie tudo, volte aqui e cole-o abaixo.",
  "2. Cole o texto",
  "Cole o texto da página da Epic",
  "Esse não é o texto com que termina o início de sessão da Epic. Contém «authorizationCode».",
  "Depois de iniciar sessão, a Amazon mostra a sua página inicial. Copie o endereço dessa página, volte aqui e cole-o abaixo.",
  "Cole o endereço da página da Amazon",
  "Inicie sessão para a sua TV",
  "Introduza o código mostrado na sua TV, ao lado da imagem para ler.",
  "O código da sua TV",
  "Continuar",
  "Esse não é o código. São 16 letras e números: compare-os um a um com a sua TV.",
  "O Crumpet Market na sua TV pediu isto. Continue apenas se acabou de escrever o código do ecrã da sua própria TV. Dois passos:"
 ],
 "it": [
  "Accedi a {S} per la tua TV",
  "Lo ha chiesto Crumpet Market sulla tua TV. Continua solo se hai appena scansionato questo codice dallo schermo della tua TV. Due passaggi:",
  "1. Accedi a {S}",
  "Apri l'accesso a {S}",
  "Dopo l'accesso, {S} mostra una pagina vuota. Copia l'indirizzo di quella pagina, torna qui e incollalo sotto.",
  "2. Incolla l'indirizzo",
  "Incolla l'indirizzo della pagina vuota di {S}",
  "Invia alla TV",
  "Non è l'indirizzo a cui termina l'accesso a {S}. Contiene «{C}».",
  "Questa pagina non è stata aperta dal codice sulla tua TV, oppure il codice è troppo vecchio. Scansionalo di nuovo.",
  "Niente di ciò che incolli viene inviato al server di questa pagina. Viene sigillato nel tuo browser con una chiave mostrata solo nel codice sullo schermo della tua TV e poi consegnato alla tua TV sulla rete di casa.",
  "Dopo l'accesso, Epic mostra una pagina con alcune righe di testo. Copiale tutte, torna qui e incollale sotto.",
  "2. Incolla il testo",
  "Incolla il testo della pagina di Epic",
  "Non è il testo con cui termina l'accesso a Epic. Contiene «authorizationCode».",
  "Dopo l'accesso, Amazon mostra la sua pagina iniziale. Copia l'indirizzo di quella pagina, torna qui e incollalo sotto.",
  "Incolla l'indirizzo della pagina di Amazon",
  "Accedi per la tua TV",
  "Inserisci il codice mostrato sulla tua TV, accanto all'immagine da scansionare.",
  "Il codice sulla tua TV",
  "Continua",
  "Non è il codice. Sono 16 lettere e numeri: confrontali uno per uno con la tua TV.",
  "Lo ha chiesto Crumpet Market sulla tua TV. Continua solo se hai appena digitato il codice dallo schermo della tua TV. Due passaggi:"
 ],
 "ru": [
  "Вход в {S} для вашего телевизора",
  "Об этом попросил Crumpet Market на вашем телевизоре. Продолжайте, только если вы только что отсканировали этот код с экрана своего телевизора. Два шага:",
  "1. Войдите в {S}",
  "Открыть вход в {S}",
  "После входа {S} покажет пустую страницу. Скопируйте адрес этой страницы, вернитесь сюда и вставьте его ниже.",
  "2. Вставьте адрес",
  "Вставьте адрес пустой страницы {S}",
  "Отправить на телевизор",
  "Это не тот адрес, на котором заканчивается вход в {S}. В нём есть «{C}».",
  "Эта страница открыта не по коду с вашего телевизора, или код слишком старый. Отсканируйте его снова.",
  "Ничего из вставленного не отправляется на сервер этой страницы. Оно запечатывается в вашем браузере ключом, который был показан только в коде на экране вашего телевизора, и передаётся телевизору в домашней сети.",
  "После входа Epic покажет страницу с несколькими строками текста. Скопируйте его целиком, вернитесь сюда и вставьте ниже.",
  "2. Вставьте текст",
  "Вставьте текст страницы Epic",
  "Это не тот текст, которым заканчивается вход в Epic. В нём есть «authorizationCode».",
  "После входа Amazon покажет свою главную страницу. Скопируйте адрес этой страницы, вернитесь сюда и вставьте его ниже.",
  "Вставьте адрес страницы Amazon",
  "Вход для вашего телевизора",
  "Введите код, показанный на телевизоре рядом с картинкой для сканирования.",
  "Код на вашем телевизоре",
  "Продолжить",
  "Это не тот код. В нём 16 букв и цифр: сверьте каждую с телевизором.",
  "Об этом попросил Crumpet Market на вашем телевизоре. Продолжайте, только если вы только что ввели код с экрана своего телевизора. Два шага:"
 ],
 "zh": [
  "为你的电视登录 {S}",
  "你电视上的 Crumpet Market 请求进行此操作。只有在你刚刚从自己电视的屏幕上扫描了这个二维码时才继续。分两步：",
  "1. 登录 {S}",
  "打开 {S} 登录页面",
  "登录后，{S} 会显示一个空白页面。复制该页面的地址，回到这里并粘贴在下面。",
  "2. 粘贴地址",
  "粘贴 {S} 空白页面的地址",
  "发送到电视",
  "这不是 {S} 登录结束时的地址。那个地址里有“{C}”。",
  "此页面不是通过你电视上的二维码打开的，或者二维码已过期。请重新扫描。",
  "你粘贴的内容不会发送到此页面的服务器。它会在你的浏览器中用仅在你电视屏幕上的二维码里出现过的密钥加密，然后在家庭网络中交给你的电视。",
  "登录后，Epic 会显示一个只有几行文字的页面。复制全部文字，回到这里并粘贴在下面。",
  "2. 粘贴文字",
  "粘贴 Epic 页面上的文字",
  "这不是 Epic 登录结束时的文字。那段文字里有“authorizationCode”。",
  "登录后，Amazon 会显示它的首页。复制该页面的地址，回到这里并粘贴在下面。",
  "粘贴 Amazon 页面的地址",
  "为你的电视登录",
  "输入电视上二维码旁边显示的代码。",
  "电视上的代码",
  "继续",
  "代码不对。代码由 16 个字母和数字组成：请与电视逐一核对。",
  "你电视上的 Crumpet Market 请求进行此操作。只有在你刚刚输入了自己电视屏幕上的代码时才继续。分两步："
 ],
 "ja": [
  "テレビ用に {S} にサインイン",
  "テレビの Crumpet Market からの依頼です。ご自分のテレビの画面からこのコードを今読み取った場合にのみ進めてください。手順は 2 つです。",
  "1. {S} にサインイン",
  "{S} のサインインを開く",
  "サインインすると、{S} は空白のページを表示します。そのページのアドレスをコピーし、ここに戻って下に貼り付けてください。",
  "2. アドレスを貼り付け",
  "{S} の空白ページのアドレスを貼り付け",
  "テレビに送信",
  "それは {S} のサインインが終わるアドレスではありません。「{C}」が含まれているはずです。",
  "このページはテレビのコードから開かれていないか、コードが古すぎます。もう一度読み取ってください。",
  "貼り付けた内容がこのページのサーバーに送られることはありません。テレビの画面のコードにだけ表示された鍵でブラウザー内で封をし、家庭内ネットワークでテレビに渡します。",
  "サインインすると、Epic は数行の文字だけのページを表示します。すべてコピーし、ここに戻って下に貼り付けてください。",
  "2. 文字を貼り付け",
  "Epic のページの文字を貼り付け",
  "それは Epic のサインインの最後に表示される文字ではありません。「authorizationCode」が含まれているはずです。",
  "サインインすると、Amazon はトップページを表示します。そのページのアドレスをコピーし、ここに戻って下に貼り付けてください。",
  "Amazon のページのアドレスを貼り付け",
  "テレビ用にサインイン",
  "テレビの読み取り用の画像の横に表示されているコードを入力してください。",
  "テレビのコード",
  "続ける",
  "コードが違います。16 文字の英数字です。テレビと 1 文字ずつ見比べてください。",
  "テレビの Crumpet Market からの依頼です。ご自分のテレビの画面のコードを今入力した場合にのみ進めてください。手順は 2 つです。"
 ],
 "ko": [
  "TV용 {S} 로그인",
  "TV의 Crumpet Market가 요청했습니다. 방금 본인 TV 화면에서 이 코드를 스캔한 경우에만 계속하세요. 두 단계입니다.",
  "1. {S}에 로그인",
  "{S} 로그인 열기",
  "로그인하면 {S}이(가) 빈 페이지를 보여 줍니다. 그 페이지의 주소를 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요.",
  "2. 주소 붙여넣기",
  "{S} 빈 페이지의 주소 붙여넣기",
  "TV로 보내기",
  "{S} 로그인이 끝나는 주소가 아닙니다. 그 주소에는 “{C}”가 들어 있습니다.",
  "이 페이지가 TV의 코드로 열리지 않았거나 코드가 너무 오래되었습니다. 다시 스캔하세요.",
  "붙여 넣은 내용은 이 페이지의 서버로 보내지 않습니다. TV 화면의 코드에만 표시된 키로 브라우저에서 봉인한 뒤 가정 내 네트워크에서 TV에 전달합니다.",
  "로그인하면 Epic이 몇 줄의 텍스트가 있는 페이지를 보여 줍니다. 모두 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요.",
  "2. 텍스트 붙여넣기",
  "Epic 페이지의 텍스트 붙여넣기",
  "Epic 로그인이 끝날 때 나오는 텍스트가 아닙니다. 그 텍스트에는 “authorizationCode”가 들어 있습니다.",
  "로그인하면 Amazon이 첫 페이지를 보여 줍니다. 그 페이지의 주소를 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요.",
  "Amazon 페이지의 주소 붙여넣기",
  "TV용 로그인",
  "TV의 스캔용 그림 옆에 표시된 코드를 입력하세요.",
  "TV의 코드",
  "계속",
  "코드가 아닙니다. 16자리 영문자와 숫자입니다. TV와 하나씩 비교해 보세요.",
  "TV의 Crumpet Market가 요청했습니다. 방금 본인 TV 화면의 코드를 입력한 경우에만 계속하세요. 두 단계입니다."
 ],
 "hi": [
  "अपने टीवी के लिए {S} में साइन इन करें",
  "आपके टीवी के Crumpet Market ने यह माँगा है। तभी आगे बढ़ें जब आपने यह कोड अभी-अभी अपने ही टीवी की स्क्रीन से स्कैन किया हो। दो चरण:",
  "1. {S} में साइन इन करें",
  "{S} का साइन-इन खोलें",
  "साइन इन करने के बाद {S} एक खाली पेज दिखाता है। उस पेज का पता कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें।",
  "2. पता पेस्ट करें",
  "{S} के खाली पेज का पता पेस्ट करें",
  "टीवी को भेजें",
  "यह वह पता नहीं है जिस पर {S} का साइन-इन खत्म होता है। उसमें “{C}” होता है।",
  "यह पेज आपके टीवी के कोड से नहीं खोला गया, या कोड बहुत पुराना है। उसे फिर से स्कैन करें।",
  "आप जो पेस्ट करते हैं वह इस पेज के सर्वर को नहीं भेजा जाता। उसे आपके ब्राउज़र में उस कुंजी से सील किया जाता है जो केवल आपके टीवी की स्क्रीन के कोड में दिखाई गई थी, फिर आपके घर के नेटवर्क पर आपके टीवी को दिया जाता है।",
  "साइन इन करने के बाद Epic कुछ पंक्तियों के टेक्स्ट वाला एक पेज दिखाता है। पूरा टेक्स्ट कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें।",
  "2. टेक्स्ट पेस्ट करें",
  "Epic के पेज का टेक्स्ट पेस्ट करें",
  "यह वह टेक्स्ट नहीं है जिस पर Epic का साइन-इन खत्म होता है। उसमें “authorizationCode” होता है।",
  "साइन इन करने के बाद Amazon अपना मुख्य पेज दिखाता है। उस पेज का पता कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें।",
  "Amazon के पेज का पता पेस्ट करें",
  "अपने टीवी के लिए साइन इन करें",
  "अपने टीवी पर स्कैन करने वाली तस्वीर के पास दिखाया गया कोड डालें।",
  "आपके टीवी का कोड",
  "आगे बढ़ें",
  "यह वह कोड नहीं है। उसमें 16 अक्षर और अंक होते हैं: हर एक को अपने टीवी से मिलाएँ।",
  "आपके टीवी के Crumpet Market ने यह माँगा है। तभी आगे बढ़ें जब आपने अभी-अभी अपने ही टीवी की स्क्रीन का कोड टाइप किया हो। दो चरण:"
 ],
 "ar": [
  "سجّل الدخول إلى {S} لتلفازك",
  "طلب ذلك Crumpet Market على تلفازك. تابع فقط إذا كنت قد مسحت هذا الرمز للتو من شاشة تلفازك أنت. خطوتان:",
  "1. سجّل الدخول إلى {S}",
  "فتح تسجيل الدخول إلى {S}",
  "بعد تسجيل الدخول يعرض {S} صفحة فارغة. انسخ عنوان تلك الصفحة، ثم عد إلى هنا والصقه أدناه.",
  "2. الصق العنوان",
  "الصق عنوان صفحة {S} الفارغة",
  "إرسال إلى التلفاز",
  "هذا ليس العنوان الذي ينتهي عنده تسجيل الدخول إلى {S}. يحتوي ذلك العنوان على «{C}».",
  "لم تُفتح هذه الصفحة من الرمز على تلفازك، أو أن الرمز قديم جدًا. امسحه من جديد.",
  "لا يُرسل شيء مما تلصقه إلى خادم هذه الصفحة. يُختم في متصفحك بمفتاح لم يظهر إلا في الرمز على شاشة تلفازك، ثم يُسلَّم إلى تلفازك على شبكتك المنزلية.",
  "بعد تسجيل الدخول يعرض Epic صفحة فيها بضعة أسطر من النص. انسخها كلها، ثم عد إلى هنا والصقها أدناه.",
  "2. الصق النص",
  "الصق نص صفحة Epic",
  "هذا ليس النص الذي ينتهي به تسجيل الدخول إلى Epic. يحتوي ذلك النص على «authorizationCode».",
  "بعد تسجيل الدخول يعرض Amazon صفحته الرئيسية. انسخ عنوان تلك الصفحة، ثم عد إلى هنا والصقه أدناه.",
  "الصق عنوان صفحة Amazon",
  "سجّل الدخول لتلفازك",
  "أدخل الرمز الظاهر على تلفازك بجانب الصورة المخصصة للمسح.",
  "الرمز على تلفازك",
  "متابعة",
  "هذا ليس الرمز. يتكون من 16 حرفًا ورقمًا: قارن كل واحد منها بتلفازك.",
  "طلب ذلك Crumpet Market على تلفازك. تابع فقط إذا كنت قد كتبت الرمز للتو من شاشة تلفازك أنت. خطوتان:"
 ]
};

// For the kinds that are no store. In order, for a key: the title, what to do there, step two,
// the box, "that is no key", step one and its button. For a media server: the title, the
// opening line, its three boxes, what is enough for Jellyfin, "the address first". Then
// what happens to what is typed, and what a music server takes.
const OWN = {
 "en": [
  "Your key for your TV",
  "Copy your key there, come back here and paste it below. A free account is enough.",
  "2. Paste the key",
  "Paste your key",
  "That does not look like a key. Copy it again, without anything before or after it.",
  "1. Get your key at {S}",
  "Open {S}",
  "Your media server for your TV",
  "Crumpet Market on your TV asked for this. Go on only if the code came from your own TV's screen just now.",
  "Address, such as 192.168.1.10:8096",
  "Your name there",
  "Your password there",
  "Jellyfin can also be signed in to with a code: then the address is enough.",
  "Give the server's address first.",
  "What you type is not sent to this page's server. It is sealed in your browser for your TV, then handed to it on your home network.",
  "A music server such as Navidrome wants your name and password too. If you made an API key there, paste it as the password and leave the name empty."
 ],
 "es": [
  "Tu clave para tu televisor",
  "Copia allí tu clave, vuelve aquí y pégala abajo. Basta con una cuenta gratuita.",
  "2. Pega la clave",
  "Pega tu clave",
  "Eso no parece una clave. Cópiala de nuevo, sin nada delante ni detrás.",
  "1. Consigue tu clave en {S}",
  "Abrir {S}",
  "Tu servidor multimedia para tu televisor",
  "Crumpet Market, en tu televisor, lo ha pedido. Continúa solo si el código acaba de aparecer en la pantalla de tu propio televisor.",
  "Dirección, p. ej. 192.168.1.10:8096",
  "Tu nombre allí",
  "Tu contraseña allí",
  "En Jellyfin también se puede iniciar sesión con un código: entonces basta con la dirección.",
  "Escribe primero la dirección del servidor.",
  "Lo que escribes no se envía al servidor de esta página. Se sella en tu navegador para tu televisor y luego se le entrega en tu red doméstica.",
  "Un servidor de música como Navidrome también pide el nombre y la contraseña. Si creaste allí una clave de API, pégala como contraseña y deja el nombre vacío."
 ],
 "fr": [
  "Votre clé pour votre téléviseur",
  "Copiez-y votre clé, revenez ici et collez-la ci-dessous. Un compte gratuit suffit.",
  "2. Collez la clé",
  "Collez votre clé",
  "Cela ne ressemble pas à une clé. Copiez-la à nouveau, sans rien avant ni après.",
  "1. Obtenez votre clé chez {S}",
  "Ouvrir {S}",
  "Votre serveur multimédia pour votre téléviseur",
  "Crumpet Market, sur votre téléviseur, l'a demandé. Ne continuez que si le code vient de s'afficher sur l'écran de votre propre téléviseur.",
  "Adresse, par ex. 192.168.1.10:8096",
  "Votre nom sur ce serveur",
  "Votre mot de passe sur ce serveur",
  "Jellyfin accepte aussi une connexion par code : l'adresse suffit alors.",
  "Indiquez d'abord l'adresse du serveur.",
  "Ce que vous saisissez n'est pas envoyé au serveur de cette page. C'est scellé dans votre navigateur pour votre téléviseur, puis remis à celui-ci sur votre réseau domestique.",
  "Un serveur de musique comme Navidrome demande aussi le nom et le mot de passe. Si vous y avez créé une clé d'API, collez-la comme mot de passe et laissez le nom vide."
 ],
 "de": [
  "Dein Schlüssel für deinen Fernseher",
  "Kopiere dort deinen Schlüssel, komm hierher zurück und füge ihn unten ein. Ein kostenloses Konto genügt.",
  "2. Schlüssel einfügen",
  "Deinen Schlüssel einfügen",
  "Das sieht nicht nach einem Schlüssel aus. Kopiere ihn noch einmal, ohne etwas davor oder dahinter.",
  "1. Hol dir deinen Schlüssel bei {S}",
  "{S} öffnen",
  "Dein Medienserver für deinen Fernseher",
  "Crumpet Market auf deinem Fernseher hat darum gebeten. Mach nur weiter, wenn der Code gerade eben auf dem Bildschirm deines eigenen Fernsehers stand.",
  "Adresse, etwa 192.168.1.10:8096",
  "Dein Name dort",
  "Dein Passwort dort",
  "Bei Jellyfin kannst du dich auch mit einem Code anmelden: Dann genügt die Adresse.",
  "Gib zuerst die Adresse des Servers an.",
  "Was du eingibst, wird nicht an den Server dieser Seite gesendet. Es wird in deinem Browser für deinen Fernseher versiegelt und ihm dann in deinem Heimnetz übergeben.",
  "Ein Musikserver wie Navidrome braucht auch Namen und Passwort. Wenn du dort einen API-Schlüssel erstellt hast, füge ihn als Passwort ein und lass den Namen leer."
 ],
 "pt": [
  "A sua chave para a sua TV",
  "Copie lá a sua chave, volte aqui e cole-a abaixo. Basta uma conta gratuita.",
  "2. Cole a chave",
  "Cole a sua chave",
  "Isso não parece uma chave. Copie-a de novo, sem nada antes nem depois.",
  "1. Obtenha a sua chave no {S}",
  "Abrir {S}",
  "O seu servidor multimédia para a sua TV",
  "O Crumpet Market na sua TV pediu isto. Continue apenas se o código acabou de aparecer no ecrã da sua própria TV.",
  "Endereço, ex.: 192.168.1.10:8096",
  "O seu nome lá",
  "A sua palavra-passe lá",
  "No Jellyfin também se pode iniciar sessão com um código: nesse caso basta o endereço.",
  "Indique primeiro o endereço do servidor.",
  "O que escrever não é enviado para o servidor desta página. É selado no seu navegador para a sua TV e depois entregue a ela na sua rede doméstica.",
  "Um servidor de música como o Navidrome pede também o nome e a palavra-passe. Se criou lá uma chave de API, cole-a como palavra-passe e deixe o nome vazio."
 ],
 "it": [
  "La tua chiave per la tua TV",
  "Copia lì la tua chiave, torna qui e incollala sotto. Basta un account gratuito.",
  "2. Incolla la chiave",
  "Incolla la tua chiave",
  "Non sembra una chiave. Copiala di nuovo, senza nulla prima o dopo.",
  "1. Ottieni la tua chiave su {S}",
  "Apri {S}",
  "Il tuo server multimediale per la tua TV",
  "Lo ha chiesto Crumpet Market sulla tua TV. Continua solo se il codice è appena apparso sullo schermo della tua TV.",
  "Indirizzo, es. 192.168.1.10:8096",
  "Il tuo nome sul server",
  "La tua password sul server",
  "Su Jellyfin si può accedere anche con un codice: allora basta l'indirizzo.",
  "Indica prima l'indirizzo del server.",
  "Ciò che scrivi non viene inviato al server di questa pagina. Viene sigillato nel tuo browser per la tua TV e poi consegnato alla TV sulla rete di casa.",
  "Un server musicale come Navidrome vuole anche nome e password. Se lì hai creato una chiave API, incollala come password e lascia vuoto il nome."
 ],
 "ru": [
  "Ваш ключ для вашего телевизора",
  "Скопируйте там свой ключ, вернитесь сюда и вставьте его ниже. Достаточно бесплатной учётной записи.",
  "2. Вставьте ключ",
  "Вставьте свой ключ",
  "Это не похоже на ключ. Скопируйте его ещё раз, без ничего до и после.",
  "1. Получите ключ на {S}",
  "Открыть {S}",
  "Ваш медиасервер для вашего телевизора",
  "Об этом попросил Crumpet Market на вашем телевизоре. Продолжайте, только если код только что был на экране вашего собственного телевизора.",
  "Адрес, например 192.168.1.10:8096",
  "Ваше имя на сервере",
  "Ваш пароль на сервере",
  "В Jellyfin можно войти и по коду: тогда достаточно адреса.",
  "Сначала укажите адрес сервера.",
  "Введённое не отправляется на сервер этой страницы. Оно запечатывается в вашем браузере для вашего телевизора и передаётся ему в домашней сети.",
  "Музыкальному серверу, например Navidrome, нужны также имя и пароль. Если вы создали там ключ API, вставьте его вместо пароля, а имя оставьте пустым."
 ],
 "zh": [
  "用于电视的密钥",
  "在那里复制你的密钥，回到这里并粘贴在下面。免费账户就够了。",
  "2. 粘贴密钥",
  "粘贴你的密钥",
  "这看起来不像密钥。请重新复制，前后不要带其他内容。",
  "1. 在 {S} 获取你的密钥",
  "打开 {S}",
  "用于电视的媒体服务器",
  "你电视上的 Crumpet Market 请求进行此操作。只有当代码刚刚显示在你自己电视的屏幕上时才继续。",
  "服务器地址，例如 192.168.1.10:8096",
  "你在那里的用户名",
  "你在那里的密码",
  "Jellyfin 也可以用代码登录：这时只需要地址。",
  "请先填写服务器地址。",
  "你输入的内容不会发送到此页面的服务器。它会在你的浏览器中为你的电视加密，然后在家庭网络中交给它。",
  "Navidrome 等音乐服务器还需要用户名和密码。如果你在那里创建了 API 密钥，请将它粘贴为密码，并将用户名留空。"
 ],
 "ja": [
  "テレビ用のキー",
  "そこでキーをコピーし、ここに戻って下に貼り付けてください。無料のアカウントで足ります。",
  "2. キーを貼り付け",
  "キーを貼り付け",
  "キーではないようです。前後に何も付けずに、もう一度コピーしてください。",
  "1. {S} でキーを取得",
  "{S} を開く",
  "テレビ用のメディアサーバー",
  "テレビの Crumpet Market からの依頼です。コードがご自分のテレビの画面に今表示されたものである場合にのみ進めてください。",
  "サーバーのアドレス（例: 192.168.1.10:8096）",
  "サーバーでの名前",
  "サーバーでのパスワード",
  "Jellyfin にはコードでもサインインできます。その場合はアドレスだけで足ります。",
  "先にサーバーのアドレスを入力してください。",
  "入力した内容がこのページのサーバーに送られることはありません。ブラウザー内でテレビ宛てに封をし、家庭内ネットワークで渡します。",
  "Navidrome などの音楽サーバーでは、名前とパスワードも必要です。そこで API キーを作った場合は、パスワードの欄に貼り付け、名前は空のままにしてください。"
 ],
 "ko": [
  "TV용 키",
  "그곳에서 키를 복사한 뒤 여기로 돌아와 아래에 붙여 넣으세요. 무료 계정이면 충분합니다.",
  "2. 키 붙여넣기",
  "키 붙여넣기",
  "키가 아닌 것 같습니다. 앞뒤에 아무것도 없이 다시 복사하세요.",
  "1. {S}에서 키 받기",
  "{S} 열기",
  "TV용 미디어 서버",
  "TV의 Crumpet Market가 요청했습니다. 코드가 방금 본인 TV 화면에 나온 경우에만 계속하세요.",
  "서버 주소, 예: 192.168.1.10:8096",
  "서버에서 쓰는 이름",
  "서버에서 쓰는 비밀번호",
  "Jellyfin은 코드로도 로그인할 수 있습니다. 그때는 주소만 있으면 됩니다.",
  "먼저 서버 주소를 입력하세요.",
  "입력한 내용은 이 페이지의 서버로 보내지 않습니다. 브라우저에서 내 TV용으로 봉인한 뒤 가정 내 네트워크에서 TV에 전달합니다.",
  "Navidrome 같은 음악 서버에는 이름과 비밀번호도 필요합니다. 그곳에서 API 키를 만들었다면 비밀번호 칸에 붙여 넣고 이름은 비워 두세요."
 ],
 "hi": [
  "आपके टीवी के लिए आपकी कुंजी",
  "वहाँ अपनी कुंजी कॉपी करें, यहाँ वापस आएँ और नीचे पेस्ट करें। मुफ़्त खाता काफ़ी है।",
  "2. कुंजी पेस्ट करें",
  "अपनी कुंजी पेस्ट करें",
  "यह कुंजी जैसी नहीं लगती। उसे फिर से कॉपी करें, आगे-पीछे कुछ भी न हो।",
  "1. {S} से अपनी कुंजी लें",
  "{S} खोलें",
  "आपके टीवी के लिए आपका मीडिया सर्वर",
  "आपके टीवी के Crumpet Market ने यह माँगा है। तभी आगे बढ़ें जब कोड अभी-अभी आपके अपने टीवी की स्क्रीन पर दिखा हो।",
  "सर्वर का पता, जैसे 192.168.1.10:8096",
  "वहाँ आपका नाम",
  "वहाँ आपका पासवर्ड",
  "Jellyfin में कोड से भी साइन इन किया जा सकता है: तब पता काफ़ी है।",
  "पहले सर्वर का पता दें।",
  "आप जो टाइप करते हैं वह इस पेज के सर्वर को नहीं भेजा जाता। उसे आपके ब्राउज़र में आपके टीवी के लिए सील किया जाता है, फिर आपके घर के नेटवर्क पर उसे दिया जाता है।",
  "Navidrome जैसे संगीत सर्वर को नाम और पासवर्ड भी चाहिए। अगर आपने वहाँ API कुंजी बनाई है, तो उसे पासवर्ड की जगह पेस्ट करें और नाम खाली छोड़ दें।"
 ],
 "ar": [
  "مفتاحك لتلفازك",
  "انسخ مفتاحك من هناك، ثم عد إلى هنا والصقه أدناه. يكفي حساب مجاني.",
  "2. الصق المفتاح",
  "الصق مفتاحك",
  "لا يبدو هذا مفتاحًا. انسخه من جديد دون أي شيء قبله أو بعده.",
  "1. احصل على مفتاحك من {S}",
  "فتح {S}",
  "خادم الوسائط الخاص بك لتلفازك",
  "طلب ذلك Crumpet Market على تلفازك. تابع فقط إذا كان الرمز قد ظهر للتو على شاشة تلفازك أنت.",
  "عنوان الخادم، مثل 192.168.1.10:8096",
  "اسمك على الخادم",
  "كلمة مرورك على الخادم",
  "يمكن أيضًا تسجيل الدخول إلى Jellyfin برمز: عندها يكفي العنوان.",
  "اكتب عنوان الخادم أولًا.",
  "لا يُرسل ما تكتبه إلى خادم هذه الصفحة. يُختم في متصفحك لتلفازك، ثم يُسلَّم إليه على شبكتك المنزلية.",
  "يحتاج خادم موسيقى مثل Navidrome إلى الاسم وكلمة المرور أيضًا. إن أنشأت مفتاح API هناك، فالصقه مكان كلمة المرور واترك الاسم فارغًا."
 ]
};

(function () {
  // Inside another site's page this one does nothing: whoever framed it could lay
  // their own page over it and have the person paste a sign-in into theirs.
  const framed = (function () {
    try {
      return window.top !== window.self;
    } catch (e) {
      return true;
    }
  })();
  const browsers = String((typeof navigator !== 'undefined' && navigator.language) || 'en').slice(0, 2);
  const put = (id, text) => (document.getElementById(id).textContent = text);
  const show = (id, shown) => (document.getElementById(id).hidden = !shown);

  // The words for one sign-in (or none yet), in the person's language.
  function words(want) {
    const language = (want && WORDS[want.language] && want.language) || (WORDS[browsers] ? browsers : 'en');
    document.documentElement.lang = language;
    document.documentElement.dir = language === 'ar' ? 'rtl' : 'ltr';
    const all = WORDS[language].slice();
    if (!want) return all;
    if (want.what === 'epic') [all[4], all[5], all[6], all[8]] = all.slice(11, 15);
    if (want.what === 'amazon') [all[4], all[6]] = all.slice(15, 17);
    const own = OWN[language];
    if (want.what === 'streaming') {
      [all[0], all[4], all[5], all[6], all[8], all[2], all[3]] = own;
    }
    if (want.what === 'server') return own.slice(7);
    const { name, has } = STORES[want.what];
    return all.map((text) => text.replaceAll('{S}', name).replaceAll('{C}', has));
  }

  // The two steps: sign in at the store, and send what it ends with to the TV.
  async function steps(want, typed) {
    const said = words(want);
    document.getElementById('open').href = await opens(want);
    put('title', said[0]);
    put('note', said[10]);
    put('wrong', '');
    put('intro', typed ? said[22] : said[1]);
    put('one', said[2]);
    put('open', said[3]);
    put('after', said[4]);
    put('two', said[5]);
    put('send', said[7]);
    put('where', shownTo(want));
    const pasted = document.getElementById('pasted');
    pasted.placeholder = said[6];
    pasted.setAttribute('aria-label', said[6]);
    show('ask', false);
    show('steps', true);
    document.getElementById('send').addEventListener('click', async () => {
      const code = codeIn(pasted.value, want.what);
      if (!code) {
        put('wrong', said[8]);
        return;
      }
      put('wrong', '');
      await send(want, code);
    });
  }

  // Sealed here, in this browser; then on to the TV, which alone can open it. In this page's
  // place: nothing is left to do on it, and Back does not lead to it again.
  async function send(want, text) {
    let sealed;
    try {
      sealed = await sealFor(want, text);
    } catch {
      // (The code held no key of a TV's: it was damaged, or made up.)
      put('wrong', words(null)[9]);
      return;
    }
    location.replace(onward(want.to, sealed));
  }

  // Where the sealed code will go, shown so that it can be held against the TV: the
  // address alone, which needs no words.
  const shownTo = (want) => '\u2192 ' + want.to.replace(/\/[0-9a-f]{32}$/, '');

  // A media server at home: nothing is opened first, there are only the boxes.
  function server(want) {
    const said = words(want);
    put('title', said[0]);
    put('told', said[1]);
    put('enough', said[5]);
    put('music', said[8]);
    put('note', said[7]);
    put('wrong', '');
    put('hand-over', WORDS[document.documentElement.lang][7]);
    put('to', shownTo(want));
    const boxes = ['address', 'name', 'password'].map((id) => document.getElementById(id));
    boxes.forEach((box, at) => {
      box.placeholder = said[2 + at];
      box.setAttribute('aria-label', said[2 + at]);
    });
    show('ask', false);
    show('server', true);
    document.getElementById('server').addEventListener('submit', async (event) => {
      event.preventDefault();
      const words = serverIn(...boxes.map((box) => box.value));
      if (!words) {
        put('wrong', said[6]);
        return;
      }
      await send(want, words);
    });
  }

  const go = (want, typed) => (want.what === 'server' ? server(want) : steps(want, typed));

  // No picture was scanned: ask for the code beside it.
  function ask() {
    const said = words(null);
    put('title', said[17]);
    put('type', said[18]);
    put('go', said[20]);
    const typed = document.getElementById('typed');
    typed.setAttribute('aria-label', said[19]);
    show('ask', true);
    document.getElementById('ask').addEventListener('submit', async (event) => {
      event.preventDefault();
      const want = await askedFor(typed.value);
      if (!want) {
        put('wrong', said[21]);
        return;
      }
      // Steam's own app does the rest: the letters were its address.
      if (want.what === 'steam') location.href = want.to;
      else await go(want, true);
    });
  }

  if (framed) {
    const said = words(null);
    put('title', said[17]);
    put('wrong', said[9]);
    return;
  }
  // What came after "#" is read, and at once taken out of the address, so that it is not kept
  // where addresses are. It stays with this tab alone: a phone may let go of the page while the
  // person signs in at the store in another tab, and opens it anew when they come back.
  const kept = history.state && history.state.asked;
  const hash = location.hash.length > 1 ? location.hash : (typeof kept === 'string' && kept) || '';
  if (location.hash.length > 1) history.replaceState({ asked: hash }, '', location.pathname + location.search);
  // Another code scanned into this same tab changes only what follows "#", which by itself
  // opens nothing anew.
  addEventListener('hashchange', () => location.reload());
  const want = asked(hash);
  if (want) go(want, false);
  else {
    if (hash) put('wrong', words(null)[9]);
    ask();
  }
})();
