class First<T> { final T text; First(T text) { this.text=text; } } class Other<T> {}
class TicketCode { static int readValid(int value) { First<String> bound = new First<>("a"); Other<String> empty = new Other<String>(); bound = empty; return value; } }
