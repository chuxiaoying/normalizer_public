package child;
import parent.Base;
public class Entry extends Base {
    static int run(int value) {
        Entry receiver = new Entry();
        return receiver.price(value);
    }
}
