use crate::graphql::schema::{JandaSchema, RequestBaseUrl};
use crate::jandapress::JandaPress;
use async_graphql::http::GraphiQLSource;
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{Html, IntoResponse},
};
use serde::Deserialize;

#[derive(Clone)]
pub struct GraphQLState {
    pub schema: JandaSchema,
    pub janda: JandaPress,
}

#[derive(Deserialize)]
pub struct GraphQLGetQuery {
    pub query: Option<String>,
}

pub async fn graphql_post_handler(
    State(state): State<GraphQLState>,
    headers: HeaderMap,
    req: GraphQLRequest,
) -> GraphQLResponse {
    let base_url = RequestBaseUrl(state.janda.resolve_public_base_url(&headers));
    state
        .schema
        .execute(req.into_inner().data(base_url))
        .await
        .into()
}

pub async fn graphql_get_handler(
    State(state): State<GraphQLState>,
    headers: HeaderMap,
    Query(query_params): Query<GraphQLGetQuery>,
) -> impl IntoResponse {
    if let Some(q) = query_params.query {
        let base_url = RequestBaseUrl(state.janda.resolve_public_base_url(&headers));
        let request = async_graphql::Request::new(q).data(base_url);
        let response = state.schema.execute(request).await;
        return GraphQLResponse::from(response).into_response();
    }

    Html(GraphiQLSource::build().endpoint("/graphql").finish()).into_response()
}
