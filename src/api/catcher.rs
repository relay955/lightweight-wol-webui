use rocket::Request;
use rocket::fs::NamedFile;
use rocket::http::Status;
use rocket::response::status::Custom;
use rocket::serde::json::Json;
use crate::error::{ApiErrorFormat, SystemError};

#[catch(401)]
pub fn unauthorized(req: &Request) -> Json<ApiErrorFormat> {
    if let Some(error) = req.local_cache(|| None::<SystemError>) {
        if let SystemError::APIError(_, code, message) = error {
            return Json(ApiErrorFormat::new(*code, message.clone()));
        }
    }
    Json(ApiErrorFormat::new(0, "Login required"))
}

#[catch(404)]
pub async fn not_found(req: &Request<'_>) -> Result<Custom<NamedFile>, Json<ApiErrorFormat>> {
    if !req.uri().path().as_str().starts_with("/api") {
        if let Ok(index) = NamedFile::open("./static/index.html").await {
            return Ok(Custom(Status::Ok, index));
        }
    }
    Err(Json(ApiErrorFormat::new(404, "Not found")))
}
