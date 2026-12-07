class Box<T> { final T value; Box(T value) { this.value = value; } }
class TicketCode {
    static int unused(Box<void> box) { return 4; }
    static int readValid(int value) { return value; }
}
