package dev.gitview.android.ui.screens

import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import dev.gitview.android.GitHubLink
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.ui.components.openInBrowser

// A post shown formatted, with its headings, lists and links, as the desktop shows it in a web
// view. A link to GitHub opens in Gitview when it can, and anything else in the browser.
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PageScreen(app: AppViewModel, page: Route.Page) {
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text(page.title, maxLines = 2) },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
			)
		},
	) { padding ->
		Column(Modifier.padding(padding).fillMaxSize()) {
			AndroidView(
				modifier = Modifier.fillMaxSize(),
				factory = { context ->
					WebView(context).apply {
						// Only GitHub's own rendering is shown, and it needs no scripts.
						settings.javaScriptEnabled = false
						webViewClient =
							object : WebViewClient() {
								override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
									val url = request.url.toString()
									val route = GitHubLink.parse(url)
									if (route != null) app.openRoute(route) else openInBrowser(context, url)
									return true
								}
							}
						loadDataWithBaseURL("https://github.com/", document(page), "text/html", "utf-8", null)
					}
				},
			)
		}
	}
}

private fun escape(text: String) = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

private fun document(page: Route.Page): String {
	val meta = if (page.meta.isNotEmpty()) "<p>${escape(page.meta)}</p>" else ""
	return """
		<!DOCTYPE html><html><head><meta charset="utf-8">
		<meta name="viewport" content="width=device-width, initial-scale=1">
		<style>:root { color-scheme: light dark; } body { font-family: sans-serif; overflow-wrap: anywhere; }
		pre { white-space: pre-wrap; }</style>
		<title>${escape(page.title)}</title></head>
		<body><h1>${escape(page.title)}</h1>$meta${page.html}</body></html>
		""".trimIndent()
}
