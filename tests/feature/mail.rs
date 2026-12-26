use app::reports::TestMail;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_command_sends_a_test_email(app: Application) {
    let mail = mail::fake();
    app.command("mail:test ana@b.test").await.assert_successful();
    mail.assert_sent_where::<TestMail>(|sent| sent.has_to("ana@b.test"));
}
