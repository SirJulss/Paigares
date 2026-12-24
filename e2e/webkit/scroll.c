// Scrolls and zooms the editor in WebKitGTK and asks whether the screen shows what the page has
// drawn. Built and run by run.sh; README.md says why the other tests cannot ask this.
//
//   scroll <url of the UI with ?mock=demo>
//
// After every trip it takes the picture of the screen, makes WebKitGTK present every canvas again
// (one pixel is written back as it was) and takes a second picture. The two must be equal.
#include <gtk/gtk.h>
#include <string.h>
#include <webkit2/webkit2.h>

#define WIDTH 1280
#define HEIGHT 800
#define EDGE 24 // the scrollbar at the right fades in its own time

static WebKitWebView *view;
static char *answer;

// The first lecture of the demo: three pages of ink.
static const char *OPEN =
    "const mock = window.paigaresMock;"
    "if (!mock) return 'waiting';"
    "const { courses } = await mock.call('library.list', {});"
    "const course = courses[0].id;"
    "const { sections } = await mock.call('course.get', { course });"
    "location.hash = '#/course/' + course + '/lecture/' + sections[0].id;"
    "return 'open';";
static const char *READY =
    "return document.querySelector('[data-tiles=\"ready\"]') ? 'ready' : 'waiting';";
static const char *PRESENT =
    "let n = 0;"
    "for (const canvas of document.querySelectorAll('canvas')) {"
    "  const ctx = canvas.width > 0 ? canvas.getContext('2d') : null;"
    "  if (!ctx) continue;"
    "  ctx.putImageData(ctx.getImageData(0, 0, 1, 1), 0, 0);"
    "  n += 1;"
    "}"
    "return String(n);";
static const char *TOP =
    "return String(Math.round(document.querySelector('[data-sheet]').getBoundingClientRect().top));";

static void wait_ms(int ms) {
  gint64 end = g_get_monotonic_time() + (gint64)ms * 1000;
  while (g_get_monotonic_time() < end) {
    while (gtk_events_pending()) gtk_main_iteration();
    g_usleep(1000);
  }
}

static void answered(GObject *from, GAsyncResult *result, gpointer unused) {
  (void)unused;
  GError *error = NULL;
  JSCValue *value =
      webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(from), result, &error);
  if (error) {
    answer = g_strdup_printf("error: %s", error->message);
    g_error_free(error);
    return;
  }
  answer = jsc_value_to_string(value);
  g_object_unref(value);
}

static char *run(const char *body) {
  g_clear_pointer(&answer, g_free);
  webkit_web_view_call_async_javascript_function(view, body, -1, NULL, NULL, NULL, NULL, answered,
                                                 NULL);
  for (int i = 0; i < 1000 && !answer; i++) wait_ms(10);
  if (!answer) answer = g_strdup("no answer");
  return answer;
}

static void wait_for(const char *what, const char *body, const char *wanted) {
  for (int i = 0; i < 150; i++) {
    if (!strcmp(run(body), wanted)) return;
    wait_ms(200);
  }
  g_printerr("timed out waiting for %s, last answer: %s\n", what, answer);
  exit(1);
}

static GdkDevice *pointer(void) {
  return gdk_seat_get_pointer(gdk_display_get_default_seat(gdk_display_get_default()));
}

// `turns` of the wheel, each in small steps with a frame of its own, as a hand turns it.
static void wheel(int turns) {
  for (int i = 0; i < ABS(turns) * 4; i++) {
    GdkEvent *event = gdk_event_new(GDK_SCROLL);
    event->scroll.window = g_object_ref(gtk_widget_get_window(GTK_WIDGET(view)));
    event->scroll.send_event = TRUE;
    event->scroll.time = (guint32)(g_get_monotonic_time() / 1000);
    event->scroll.x = event->scroll.x_root = WIDTH / 2;
    event->scroll.y = event->scroll.y_root = HEIGHT / 2;
    event->scroll.direction = GDK_SCROLL_SMOOTH;
    event->scroll.delta_y = turns < 0 ? -0.25 : 0.25;
    gdk_event_set_device(event, pointer());
    gdk_event_set_source_device(event, pointer());
    gtk_main_do_event(event);
    gdk_event_free(event);
    wait_ms(16);
  }
}

// What the X server shows, not what WebKit would paint for a snapshot.
static GdkPixbuf *screen(void) {
  GdkPixbuf *picture =
      gdk_pixbuf_get_from_window(gdk_get_default_root_window(), 0, 0, WIDTH, HEIGHT);
  g_assert(picture);
  return picture;
}

static int different(GdkPixbuf *a, GdkPixbuf *b) {
  int channels = gdk_pixbuf_get_n_channels(a), stride = gdk_pixbuf_get_rowstride(a), n = 0;
  const guint8 *p = gdk_pixbuf_read_pixels(a), *q = gdk_pixbuf_read_pixels(b);
  for (int y = 0; y < HEIGHT; y++)
    for (int x = 0; x < WIDTH - EDGE; x++)
      n += memcmp(p + y * stride + x * channels, q + y * stride + x * channels, 3) != 0;
  return n;
}

static int check(const char *name) {
  wait_ms(1500); // the tiles come after 150 ms of quiet, the page number fades later
  wait_for("the tiles", READY, "ready");
  wait_ms(200);
  GdkPixbuf *shown = screen();
  int canvases = atoi(run(PRESENT));
  wait_ms(400);
  GdkPixbuf *drawn = screen();
  int lost = different(shown, drawn);
  gboolean ok = lost == 0 && canvases > 0;
  g_print("%s %s: %d pixels differ, %d canvases\n", ok ? "ok    " : "not ok", name, lost, canvases);
  const char *keep = g_getenv("PICTURES");
  if (!ok && keep) {
    char *a = g_strdup_printf("%s/%s-shown.png", keep, name);
    char *b = g_strdup_printf("%s/%s-drawn.png", keep, name);
    gdk_pixbuf_save(shown, a, "png", NULL, NULL);
    gdk_pixbuf_save(drawn, b, "png", NULL, NULL);
    g_free(a);
    g_free(b);
  }
  g_object_unref(shown);
  g_object_unref(drawn);
  return ok ? 0 : 1;
}

int main(int count, char **args) {
  gtk_init(&count, &args);
  if (count != 2) {
    g_printerr("usage: scroll <url>\n");
    return 2;
  }
  GtkWidget *window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
  gtk_window_set_default_size(GTK_WINDOW(window), WIDTH, HEIGHT);
  view = WEBKIT_WEB_VIEW(webkit_web_view_new());
  gtk_container_add(GTK_CONTAINER(window), GTK_WIDGET(view));
  gtk_widget_show_all(window);
  webkit_web_view_load_uri(view, args[1]);
  g_print("WebKitGTK %u.%u.%u\n", webkit_get_major_version(), webkit_get_minor_version(),
          webkit_get_micro_version());
  wait_for("the UI", OPEN, "open");
  wait_for("the lecture", READY, "ready");

  int failed = check("opened");
  static const int TRIPS[] = {4, 8, 12, 20, 32};
  for (guint i = 0; i < G_N_ELEMENTS(TRIPS); i++) {
    char name[32];
    int from = atoi(run(TOP));
    wheel(TRIPS[i]);
    wait_ms(700);
    int to = atoi(run(TOP));
    if (to >= from) {
      g_printerr("the wheel did not scroll: %d to %d\n", from, to);
      return 1;
    }
    wheel(-TRIPS[i]);
    g_snprintf(name, sizeof name, "down-and-up-%d", from - to);
    failed += check(name);
  }
  return failed ? 1 : 0;
}
