package app.petcompanion.ui

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import app.petcompanion.flow.Note
import app.petcompanion.pet.Copy
import app.petcompanion.pet.fillIn

/** Warm, quiet colours. Placeholder until AV's designer picks the real ones. */
@Composable
fun PetTheme(content: @Composable () -> Unit) {
    val colours =
        lightColorScheme(
            primary = Color(0xFF8A5A3C),
            onPrimary = Color.White,
            background = Color(0xFFFFF8EF),
            surface = Color(0xFFFFF8EF),
            onBackground = Color(0xFF3B2A20),
            onSurface = Color(0xFF3B2A20),
        )
    MaterialTheme(colorScheme = colours) {
        Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background, content = content)
    }
}

/** A line from docs/copy, with the pet's name filled in. */
@Composable
fun line(
    @StringRes id: Int,
    petName: String = "",
    vararg values: Pair<String, String>,
): String = fillIn(stringResource(id), petName, *values)

/** A line whose key comes from the core or depends on the pet's mode. */
@Composable
fun lineFor(
    key: String,
    petName: String,
): String = Copy.text(LocalContext.current, key, petName)

/** One screen: a heading, its content, and a short note when there is something to say. */
@Composable
fun Page(
    title: String,
    note: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val space =
        Modifier
            .fillMaxSize()
            .safeDrawingPadding()
            .verticalScroll(rememberScrollState())
            .padding(24.dp)
    Column(modifier = space, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(
            text = title,
            style = MaterialTheme.typography.headlineMedium,
            modifier = Modifier.semantics { heading() },
        )
        content()
        NoteLine(note)
    }
}

/** A short note that screen readers read out when it changes. */
@Composable
fun NoteLine(note: String?) {
    if (!note.isNullOrEmpty()) {
        Text(
            text = note,
            style = MaterialTheme.typography.bodyLarge,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
}

/** The words of a note. */
@Composable
fun wordsOf(
    note: Note?,
    petName: String,
    modeCode: String,
): String? =
    when (note) {
        null -> null
        is Note.Words -> fillIn(note.text, petName)
        is Note.Line -> line(note.id, petName)
        is Note.Toned -> lineFor("${note.key}.$modeCode", petName)
    }

/** Body text. */
@Composable
fun Words(text: String) = Text(text = text, style = MaterialTheme.typography.bodyLarge)

/** The main button. */
@Composable
fun MainButton(
    text: String,
    enabled: Boolean = true,
    onClick: () -> Unit,
) = Button(onClick = onClick, enabled = enabled, modifier = Modifier.fillMaxWidth()) { Text(text) }

/** A quieter button. */
@Composable
fun QuietButton(
    text: String,
    enabled: Boolean = true,
    onClick: () -> Unit,
) = TextButton(onClick = onClick, enabled = enabled, modifier = Modifier.fillMaxWidth()) { Text(text) }

/** A text field with its label. */
@Composable
fun Field(
    value: String,
    label: String,
    keyboard: KeyboardType = KeyboardType.Text,
    modifier: Modifier = Modifier.fillMaxWidth(),
    onChange: (String) -> Unit,
) {
    val secret = keyboard == KeyboardType.Password
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label) },
        singleLine = true,
        visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(keyboardType = keyboard),
        modifier = modifier,
    )
}

/** A setting that is on or off. */
@Composable
fun SwitchRow(
    text: String,
    on: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text = text, modifier = Modifier.weight(1f))
        Switch(checked = on, onCheckedChange = onChange)
    }
}
