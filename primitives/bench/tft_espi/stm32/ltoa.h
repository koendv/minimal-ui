/* The STM32 Arduino core 3.0 defines ltoa (itoa.c) but declares it in no
 * header; TFT_eSPI.cpp calls it. The declaration forced into every file
 * (-include). TFT_eSPI itself unchanged. */
#ifdef __cplusplus
extern "C"
#endif
char *ltoa(long value, char *s, int base);
