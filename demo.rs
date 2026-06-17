// 所有权可视化测试用例 —— 涵盖 move、borrow、copy、scope、drop 等场景

fn main() {
    // ── 1. 基本 move ──
    let s1 = String::from("hello");
    let s2 = s1; // s1 所有权 move 到 s2
    println!("{}", s2);

    // ── 2. Copy 类型不 move ──
    let x: i32 = 42;
    let y = x; // i32 是 Copy，x 仍然可用
    let z = x; // 可以继续用 x
    println!("{} {}", y, z);

    // ── 3. 不可变借用 ──
    let name = String::from("Alice");
    let r1 = &name; // 不可变借用
    let r2 = &name; // 多个不可变借用可以共存
    println!("{} {}", r1, r2);

    // ── 4. 可变借用 ──
    let mut buf = String::from("rust");
    let rm = &mut buf; // 可变借用
    rm.push_str("acean");
    println!("{}", rm);

    // ── 5. clone 避免 move ──
    let original = String::from("keep me");
    let cloned = original.clone(); // clone 不 move
    let moved = original; // 此时才 move
    println!("{} {}", cloned, moved);

    // ── 6. 嵌套作用域 + drop ──
    let outer = String::from("outer");
    {
        let inner = String::from("inner"); // inner 在此块结束时 drop
        println!("{}", inner);
    } // ← inner 在这里 drop
    println!("{}", outer); // outer 仍然有效

    // ── 7. 链式 move ──
    let a = String::from("a");
    let b = a;
    let c = b;
    let d = c;
    println!("{}", d);

    // ── 8. 函数调用中的参数传递 ──
    let msg = String::from("hello world");
    consume(msg); // msg 的所有权移入函数
    let factory = make_string(); // 函数返回值的所有权 move 到 factory
    println!("{}", factory);
}

fn consume(s: String) {
    // s 在这里被 drop
    println!("consumed: {}", s);
}

// ── 9. 函数返回 move ──
fn make_string() -> String {
    let s = String::from("factory");
    s // 所有权转移给调用者
}

// ── 10. 静态变量 ──
static GREETING: &str = "Hello, world!";
