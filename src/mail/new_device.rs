use laravel::lang;
use laravel::mail::Mailable;
use laravel::time::Timestamp;

#[derive(Mailable)]
#[mail(subject = Self::subject)]
pub struct NewDeviceEmail {
    pub intro: String,
    pub device: String,
    pub advice: String,
}

impl NewDeviceEmail {
    pub fn new(at: Timestamp, user_agent: Option<&str>) -> Self {
        let device = match user_agent {
            Some(agent) => agent.to_owned(),
            None => lang::get!("mail.new_device.unknown"),
        };

        Self {
            intro: lang::get!("mail.new_device.intro", time = at.strftime("%Y-%m-%d %H:%M UTC")),
            device: lang::get!("mail.new_device.device", device = device),
            advice: lang::get!("mail.new_device.advice"),
        }
    }

    fn subject(&self) -> String {
        lang::get!("mail.new_device.subject")
    }
}
