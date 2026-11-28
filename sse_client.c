#include <json-c/json_types.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <curl/curl.h>
#include <unistd.h>
#include <sys/types.h>
#include <sys/stat.h>
#include <fcntl.h>
#include <dirent.h>
#include <malloc.h>
#include <errno.h>
#include <stdbool.h>
#include <json-c/json.h>

#define INITIAL_BUFFER_SIZE 128

/* Called for every complete SSE line.
 * The line does not include the trailing newline.
 */
typedef void (*sse_line_callback)(const char *line, size_t length, void *userdata);

typedef struct {
	char   *buffer;
	size_t  length;
	size_t  capacity;

	sse_line_callback callback;
	void *userdata;
} sse_context;


static size_t header_cb(char * buffer, size_t size, size_t nitems, void * userdata) {
	size_t len = nitems * size;
	fprintf(stdout, "%.*s\n", (int)len, buffer);
	return len;
}

/* Grow the buffer as necessary. */
static int ensure_capacity(sse_context *ctx, size_t required) {
	if (required <= ctx->capacity)
		return 0;

	size_t new_capacity = ctx->capacity;

	while (new_capacity < required) {
		if (new_capacity > (size_t)-1 / 2) {
			new_capacity = required;
			break;
		}

		new_capacity *= 2;
	}

	char *new_buffer = realloc(ctx->buffer, new_capacity);

	if (!new_buffer)
		return -1;

	ctx->buffer = new_buffer;
	ctx->capacity = new_capacity;

	return 0;
}


/* Process all complete lines currently in the buffer. */
static void process_lines(sse_context *ctx) {
	size_t consumed = 0;

	for (size_t i = 0; i < ctx->length; i++) {
		if (ctx->buffer[i] == '\n') {
			size_t line_length = i - consumed;

			/* Strip optional CR from CRLF. */
			if (line_length > 0 &&
				ctx->buffer[i - 1] == '\r') {
				line_length--;
			}

			if (ctx->callback) {
				ctx->callback(ctx->buffer + consumed, line_length, ctx->userdata);
			}

			consumed = i + 1;
		}
	}

	/* Remove processed lines, retaining any partial line. */
	if (consumed > 0) {
		ctx->length -= consumed;

		memmove(ctx->buffer, ctx->buffer + consumed, ctx->length);
	}
}


/* libcurl receive callback. */
static size_t curl_write_cb(char *data, size_t size, size_t nmemb, void *userdata) {
	sse_context *ctx = userdata;

	if (size != 0 && nmemb > (size_t)-1 / size)
		return 0;

	size_t bytes = size * nmemb;

	if (bytes == 0)
		return 0;

	/* Reserve room for incoming data and a terminating NUL. */
	if (ensure_capacity(ctx, ctx->length + bytes + 1) != 0)
		return 0;

	memcpy(ctx->buffer + ctx->length, data, bytes);

	ctx->length += bytes;
	ctx->buffer[ctx->length] = '\0';

	process_lines(ctx);

	return bytes;
}


/* Flush any remaining data when the stream ends. */
static void flush_remaining_line(sse_context *ctx) {
	if (ctx->length == 0)
		return;

	size_t length = ctx->length;

	if (ctx->buffer[length - 1] == '\r')
		length--;

	if (ctx->callback) {
		ctx->callback(ctx->buffer, length, ctx->userdata);
	}

	ctx->length = 0;
}


/* Example SSE line callback. */
static void on_sse_line(const char *line, size_t length, void *userdata) {
	(void)userdata;

	//printf("SSE line (%zu bytes): ", length);
	//fwrite(line, 1, length, stdout);
	//putchar('\n');

	if (length > sizeof("data: ")) {
		json_tokener * tokener = json_tokener_new();
		json_object * root = json_tokener_parse_ex(tokener, line + sizeof("data: ") - 1, length - (sizeof("data: ") - 1));
		json_object * content = NULL;
		if (json_object_object_get_ex(root, "content", &content) && json_object_is_type(content, json_type_string)) {
			fprintf(stderr, "%s", json_object_get_string(content));
		}
	}

	/*
	 * SSE lines typically look like:
	 *
	 * event: message
	 * data: {"message":"hello"}
	 * id: 123
	 *
	 * An empty line marks the end of an SSE event.
	 */
}


int filesystem_loadfiletoram(const char * path, void ** data_ptr, size_t * data_sz_ptr) {
	int rc, fd = -1;
	void * data;
	ssize_t data_sz;
	struct stat file_stat;
	rc = lstat(path, &file_stat);
	if (rc == -1) {
		return -1;
	}
	if (S_ISDIR(file_stat.st_mode)) {
		errno = EISDIR;
		return -1;
	}
	data = malloc(file_stat.st_size + 1);
	if (data == NULL) {
		return -1;
	}
	fd = open(path, O_RDONLY);
	if (fd == -1) {
		goto error;
	}
	data_sz = read(fd, data, file_stat.st_size);
	if (data_sz == -1) {
		goto error;
	}
	*(((char *)data) + data_sz) = '\0';
	close(fd);
	*data_ptr = data;
	*data_sz_ptr = (size_t)data_sz;
	return 0;
error:
	if (data) {
		free(data);
	}
	if (fd != -1) {
		close(fd);
	}
	return -1;
}


json_object * make_llama_request(char * prompt) {
	json_object * obj = json_object_new_object();
	if (!obj) { return NULL; }

	json_object * v;
	v = json_object_new_string(prompt ? prompt : "");
	if (!v) {
		fprintf(stderr, "S\n");
		goto error_exit;
	}
	json_object_object_add(obj, "prompt", v);

	v = json_object_new_double(0.7);
	if (!v) {
		fprintf(stderr, "D\n");
		goto error_exit;
	}
	json_object_object_add(obj, "temperature", v);

	v = json_object_new_int(512);
	if (!v) {
		fprintf(stderr, "N\n");
		goto error_exit;
	}
	json_object_object_add(obj, "n_predict", v);

	v = json_object_new_boolean(true);
	if (!v) {
		fprintf(stderr, "B\n");
		goto error_exit;
	}
	json_object_object_add(obj, "stream", v);

	return obj;

error_exit:
	json_object_put(v);
	json_object_put(obj);
	return NULL;
}


int main(int argc, char *argv[]) {
	CURL *curl = NULL;
	CURLcode res;
	int rc;
	char * prompt;
	size_t prompt_length;
	json_object * payload_json;

	if (argc != 2) {
		fprintf(stderr, "Please supply prompt filename\n");
		return 1;
	}

	rc = filesystem_loadfiletoram(argv[1], (void **)&prompt, &prompt_length);
	if (rc) {
		fprintf(stderr, "Error loading file %s\n", argv[1]);
		return 1;
	}

	payload_json = make_llama_request(prompt);
	free(prompt);
	if (!payload_json) {
		fprintf(stderr, "Error making payload_json\n");
		return 1;
	}
	/* payload is owned by payload_json, free payload_json to free payload */
	const char * payload = json_object_to_json_string_ext(payload_json, JSON_C_TO_STRING_PLAIN);
	size_t payload_length = strlen(payload);

	if (!payload) {
		fprintf(stderr, "POST buffer allocation failed\n");
		json_object_put(payload_json);
		return 1;
	}

	fprintf(stdout, "%s\n", payload);

	/* Initialize SSE context. */
	sse_context ctx = {
		.buffer = malloc(INITIAL_BUFFER_SIZE),
		.length = 0,
		.capacity = INITIAL_BUFFER_SIZE,
		.callback = on_sse_line,
		.userdata = NULL
	};

	if (!ctx.buffer) {
		fprintf(stderr, "SSE buffer allocation failed\n");
		json_object_put(payload_json);
		free(ctx.buffer);
		return 1;
	}

	if (curl_global_init(CURL_GLOBAL_DEFAULT) != CURLE_OK) {
		fprintf(stderr, "curl initialization failed\n");
		json_object_put(payload_json);
		free(ctx.buffer);
		return 1;
	}

	curl = curl_easy_init();

	if (!curl) {
		fprintf(stderr, "curl_easy_init failed\n");
		curl_global_cleanup();
		json_object_put(payload_json);
		free(ctx.buffer);
		return 1;
	}

	curl_easy_setopt(curl, CURLOPT_URL, "http://127.0.0.1:8080/completion");

	curl_easy_setopt(curl, CURLOPT_POST, 1L);

	curl_easy_setopt(curl, CURLOPT_POSTFIELDS, payload);
	curl_easy_setopt(curl, CURLOPT_POSTFIELDSIZE_LARGE, (curl_off_t)payload_length);

	curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, curl_write_cb);
	curl_easy_setopt(curl, CURLOPT_WRITEDATA, &ctx);

	curl_easy_setopt(curl, CURLOPT_HEADERFUNCTION, header_cb);

	curl_easy_setopt(curl, CURLOPT_HTTPHEADER, curl_slist_append(NULL, "Content-Type: application/json"));

	/* Tell the server we want SSE. */
	struct curl_slist *headers = NULL;

	headers = curl_slist_append(headers, "Content-Type: application/json");
	headers = curl_slist_append(headers, "Accept: text/event-stream");

	curl_easy_setopt(curl, CURLOPT_HTTPHEADER, headers);

	/* Optional: useful for long-running SSE connections. */
	curl_easy_setopt(curl, CURLOPT_TCP_KEEPALIVE, 1L);

	res = curl_easy_perform(curl);

	/* Process a final line without a terminating newline. */
	flush_remaining_line(&ctx);

	if (res != CURLE_OK) {
		fprintf(stderr, "cURL error: %s\n", curl_easy_strerror(res));
	}

	curl_slist_free_all(headers);
	curl_easy_cleanup(curl);
	curl_global_cleanup();

	json_object_put(payload_json);
	free(ctx.buffer);

	return res == CURLE_OK ? 0 : 1;
}

