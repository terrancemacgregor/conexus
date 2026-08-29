#ifndef CONEXUS_H
#define CONEXUS_H

#ifdef __cplusplus
extern "C" {
#endif

void *conexus_open(const char *path);
void conexus_free(void *handle);
char *conexus_create_terms_list(void *handle, const char *name);
char *conexus_create_term(void *handle, const char *system_id, const char *word, const char *definition);
char *conexus_lookup(void *handle, const char *system_id, const char *word);
void conexus_string_free(char *ptr);

#ifdef __cplusplus
}
#endif

#endif
