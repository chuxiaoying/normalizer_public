class Required<T> { final T value; Required(T value) { this.value = value; } } class Use { static String value() { Required<String> missing = new Required<>(); return missing.value; } }
class TicketCode { static int readValid(int value) { return value; } }
