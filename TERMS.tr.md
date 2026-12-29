[English](TERMS.md) | **Türkçe**

# Kavra'nın şartları

*Sürüm 1, 26 Aralık 2026.*

Kavra, bir kişinin boş zamanında geliştirdiği ücretsiz ve açık kaynak bir programdır. **Okudum, kabul ediyorum** düğmesine basınca bu sayfada yazanları anladığını söylemiş olursun. [MIT lisansı](LICENSE) da geçerlidir, buradaki hiçbir şey onun sana verdiği hakları azaltmaz.

## 1. Kavra ne yapar?

Yapay zeka araçlarının kaç token harcadığını gösterir, işleri bitince haber verir, sorularını sana iletir. Sen açarsan telefonundan bilgisayarına iş verebilir, ekranını görebilir ve onu yönetebilirsin.

Kavra'yı Anthropic, OpenAI, Google, Telegram, Apple ya da Microsoft yapmadı, onaylamadı. Onların ürünleri için kendi şartları geçerlidir.

## 2. Verilerine ne olur?

**Bilgisayarında kalanlar:** projelerin, yapay zekaya yazdıkların, token sayıların. Kavra'da hesap ve reklam yok.

**Şu durumlarda bilgisayarından bir şey çıkar:**

| Ne zaman | Ne gider | Nereye |
|---|---|---|
| Günde bir kez, kapatmadıysan | Kaç kişinin Kavra kullandığını saymak için: bugün bir bilgisayarın daha kullandığı, sürüm, sistem ve bunun bu hafta, bu ay ya da ilk kez olup olmadığı. Adın ve ne yaptığın gitmez. | Sunucumuza |
| Saatte bir, kapatmadıysan | Yeni sürüm var mı sorusu | GitHub'a |
| Claude Code bilgisayarında zaten açıksa | Limitinden ne kaldığı sorusu. Bunu Claude Code kendisi sorar. | Anthropic'e |
| Şehrine bir arkadaş eklersen | Evlerin, biten iş sayın, haftalık token'ın ve seçtiğin ad. Sadece o arkadaşın açabileceği şekilde kilitli. Proje adları ancak izin verirsen | Açamayan sunucumuza ve arkadaşına |
| Telefonunu bağlarsan | Botla yazışmaların, içinde projelerinin adı ve işlerinden parçalar | Telegram'a ve sunucumuza |
| Canlı ekranı açarsan | Ekranının görüntüsü ve dokunuşların | Cloudflare'a |
| Bot üzerinden dosya ya da fotoğraf gönderirsen | O dosyalar | Telegram'a ve sunucumuza |
| Piyasayı açarsan | Takip ettiğin fiyatların adları | Yahoo'ya |
| Bize yazarsan | Yazdığın, Telegram'dan yazarsan oradaki adın | Geliştiriciye |
| Sadece Mac'te, fısıltı, yapay zekalı dudak ya da çeviri kullanırsan | Söylediğin, öndeki pencerenin yazıları ya da belgenin yazısı | Yapay zeka aracına, konuşma için Apple'a |

**Telefonunu bağlarsan sunucumuzda saklananlar:** Telegram sohbetinin numarası, Telegram'daki adın ve soyadın, bilgisayarının adı, dilin ve bilgisayarının neler yapabildiği. Mesajlar, resimler ve dosyalar saklanmaz. Kavra'nın ayarlarındaki **Bağlantıyı kaldır** bunları siler.

## 3. Telefon hakkında bilmen gerekenler

- İş verme, ekran ve dosyalar sen açana kadar kapalıdır.
- Açtıktan sonra, kilidi açık Telegram'ına giren kişi bilgisayarını kullanabilir. Telefonunu kilitli tut, Telegram'da iki adımlı doğrulamayı aç.
- Mesajlar sunucumuzdan ve Telegram'dan geçer. Bunlardan birini işleten ya da ele geçiren kişi teoride onları okuyabilir ya da senin adına mesaj gönderebilir.

Seni neyin koruduğu ve neyin korumadığı [SECURITY.md](SECURITY.md#güvenlik) dosyasında yazıyor.

## 4. Sana düşenler

- Bir komuta izin vermeden önce oku. İzin verdiğin şey senin adına yapılır.
- Önemli dosyalarının yedeğini tut. Kavra, telefondan verilen işten önce projenin kopyasını alır ama bu yedeğin yerini tutmaz.
- Kavra'yı sadece kendi bilgisayarında ya da izinli olduğun bilgisayarda kullan. İş yerinin ya da okulun kendi kuralları olabilir.
- Birini haberi olmadan izlemek ya da bilgisayarını yönetmek için kullanma.

## 5. Garanti yok

Kavra **olduğu gibi** sunulur. Hata yapabilir, durabilir, yanlış sayı gösterebilir. İçindeki fiyatlar yatırım tavsiyesi değildir.

Yasanın izin verdiği ölçüde, geliştiricisi Kavra'yı kullanmaktan doğan zarardan sorumlu değildir. Kaybolan dosyalar, kaybedilen zaman ve yapay zeka şirketine ödenen ücretler buna örnektir. Yasanın sınırlamaya izin vermediği durumlarda, örneğin kasıt ya da ağır kusur varsa, sorumluluk sınırlanmaz.

## 6. Değişiklik ve ayrılmak

Bu şartlar önemli bir şekilde değişirse Kavra onları yeniden gösterir ve yeniden sorar. Kabul etmiyorsan Kavra'yı kapat ve kaldır. Önce telefon bağlantısını kaldır ki sunucumuz da seni unutsun.

Sorun varsa bota `/oneri` yaz ya da [issue](https://github.com/ramazandetseli/kavra/issues) aç.
