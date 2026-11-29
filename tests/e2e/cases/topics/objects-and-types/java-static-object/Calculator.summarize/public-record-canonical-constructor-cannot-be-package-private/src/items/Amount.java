package items;

public record Amount(int primary) {
    Amount(int primary) { this.primary = primary; }
}
