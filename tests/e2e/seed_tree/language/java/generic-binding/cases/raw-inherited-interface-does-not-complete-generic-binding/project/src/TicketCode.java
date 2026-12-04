interface Carrier<T> { T get(T value); } interface RawCarrier extends Carrier { int other(int value); }
class TicketCode { static int readValid(int value) { return value; } }
