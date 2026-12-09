package child;
import parent.Base;
public class Entry extends Base {
    static int run(int value) {
        Base receiver = new Entry();
        return receiver.price(value);
    }
}
