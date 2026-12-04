interface ExampleService {
    private int adjust(int value) { return value + 1; }
    static int apply(int value) { return adjust(value); }
}
class TicketCode {
    static int readValid(int value) { return ExampleService.apply(value); }
}
