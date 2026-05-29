use axum::{
    extract::{Form, Json, Path, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use time::Duration as CookieDuration;
use uuid::Uuid;

use crate::{
    app::AppState,
    errors::AppError,
    models::{LoginForm, MoveRequest, MoveResponse, SignupForm},
    services::{normalize_email, validate_signup, SESSION_COOKIE},
    views::{DashboardTemplate, GameTemplate, HtmlTemplate, LoginTemplate, SignupTemplate},
};

pub async fn home(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    if state
        .auth_service
        .current_user(session_token(&jar))
        .await?
        .is_some()
    {
        Ok(Redirect::to("/dashboard").into_response())
    } else {
        Ok(Redirect::to("/login").into_response())
    }
}

pub async fn health() -> &'static str {
    "ok"
}

pub async fn login_page(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    if state
        .auth_service
        .current_user(session_token(&jar))
        .await?
        .is_some()
    {
        return Ok(Redirect::to("/dashboard").into_response());
    }

    Ok(HtmlTemplate(LoginTemplate {
        email: "",
        error: None,
    })
    .into_response())
}

pub async fn signup_page(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    if state
        .auth_service
        .current_user(session_token(&jar))
        .await?
        .is_some()
    {
        return Ok(Redirect::to("/dashboard").into_response());
    }

    Ok(HtmlTemplate(SignupTemplate {
        email: "",
        error: None,
    })
    .into_response())
}

pub async fn signup(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<SignupForm>,
) -> Result<Response, AppError> {
    let email = normalize_email(&form.email);

    if let Some(error) = validate_signup(&email, &form.password, &form.confirm_password) {
        return Ok(HtmlTemplate(SignupTemplate {
            email: &email,
            error: Some(error),
        })
        .into_response());
    }

    let user = match state
        .auth_service
        .register_user(&email, &form.password)
        .await?
    {
        Ok(user) => user,
        Err(error) => {
            return Ok(HtmlTemplate(SignupTemplate {
                email: &email,
                error: Some(error),
            })
            .into_response());
        }
    };

    let token = state
        .auth_service
        .create_session(user.id, state.session_ttl_days)
        .await?;
    let jar = jar.add(session_cookie(
        token,
        state.cookie_secure,
        state.session_ttl_days,
    ));

    Ok((jar, Redirect::to("/dashboard")).into_response())
}

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let email = normalize_email(&form.email);
    let Some(user) = state
        .auth_service
        .authenticate(&email, &form.password)
        .await?
    else {
        return Ok(invalid_login_response(&email));
    };

    let token = state
        .auth_service
        .create_session(user.id, state.session_ttl_days)
        .await?;
    let jar = jar.add(session_cookie(
        token,
        state.cookie_secure,
        state.session_ttl_days,
    ));

    Ok((jar, Redirect::to("/dashboard")).into_response())
}

pub async fn logout(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    if let Some(token) = session_token(&jar) {
        state.auth_service.delete_session(token).await?;
    }

    let jar = jar.add(expired_session_cookie(state.cookie_secure));
    Ok((jar, Redirect::to("/login")).into_response())
}

pub async fn dashboard(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    let your_games = state.game_service.load_user_games(user.id).await?;
    let open_games = state.game_service.load_open_games(user.id).await?;
    let has_your_games = !your_games.is_empty();
    let has_open_games = !open_games.is_empty();

    Ok(HtmlTemplate(DashboardTemplate {
        email: user.email,
        your_games,
        open_games,
        has_your_games,
        has_open_games,
    })
    .into_response())
}

pub async fn create_game(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    let game_id = state.game_service.create_game(user.id).await?;
    Ok(Redirect::to(&format!("/games/{game_id}")).into_response())
}

pub async fn join_game(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(game_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    state.game_service.join_game(user.id, game_id).await?;
    Ok(Redirect::to(&format!("/games/{game_id}")).into_response())
}

pub async fn cancel_game(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(game_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    if !state.game_service.cancel_game(user.id, game_id).await? {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }

    Ok(Redirect::to("/dashboard").into_response())
}

pub async fn game_page(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(game_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    let Some(game) = state.game_service.load_game_details(game_id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    let state_response = state.game_service.build_game_state(&game, user.id).await?;

    Ok(HtmlTemplate(GameTemplate {
        game_id: game.id,
        email: user.email,
        white_email: game.white_email,
        black_email: game.black_email,
        status_label: state_response.status_label,
        turn_label: state_response.turn_label,
        user_color: state_response.user_color,
        board_fen: state_response.board_fen,
        can_join: game.status == "waiting"
            && game.white_user_id != user.id
            && game.black_user_id.is_none(),
        can_cancel: matches!(game.status.as_str(), "waiting" | "active")
            && (game.white_user_id == user.id || game.black_user_id == Some(user.id)),
    })
    .into_response())
}

pub async fn game_state(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(game_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };

    let Some(game) = state.game_service.load_game_details(game_id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    Ok(Json(state.game_service.build_game_state(&game, user.id).await?).into_response())
}

pub async fn make_move(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(game_id): Path<Uuid>,
    Json(payload): Json<MoveRequest>,
) -> Result<Response, AppError> {
    let Some(user) = state.auth_service.current_user(session_token(&jar)).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };

    if let Err(error) = state
        .game_service
        .apply_move(user.id, game_id, payload)
        .await?
    {
        return Ok(Json(MoveResponse {
            ok: false,
            error: Some(error),
            state: None,
        })
        .into_response());
    }

    let Some(game) = state.game_service.load_game_details(game_id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    Ok(Json(MoveResponse {
        ok: true,
        error: None,
        state: Some(state.game_service.build_game_state(&game, user.id).await?),
    })
    .into_response())
}

fn session_token(jar: &CookieJar) -> Option<&str> {
    jar.get(SESSION_COOKIE).map(|cookie| cookie.value())
}

fn invalid_login_response(email: &str) -> Response {
    HtmlTemplate(LoginTemplate {
        email,
        error: Some("The email or password is incorrect."),
    })
    .into_response()
}

fn session_cookie(token: String, secure: bool, ttl_days: i64) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, token))
        .path("/")
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .max_age(CookieDuration::days(ttl_days))
        .build()
}

fn expired_session_cookie(secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, ""))
        .path("/")
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .max_age(CookieDuration::seconds(0))
        .build()
}
