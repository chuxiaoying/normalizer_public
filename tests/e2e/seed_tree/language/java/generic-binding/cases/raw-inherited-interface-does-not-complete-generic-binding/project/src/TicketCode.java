interface Carrier<T> { T get(T value); } interface RawCarrier extends Carrier { int other(int value); }
class TicketCode { static int readValid(int value) { RawCarrier spare = null; return spare == null ? value : 0; } }
