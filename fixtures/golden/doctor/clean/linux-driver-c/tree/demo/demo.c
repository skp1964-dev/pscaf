#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/init.h>

static int __init demo_init(void)
{
    pr_info("demo: loaded\n");
    return 0;
}

static void __exit demo_exit(void)
{
    pr_info("demo: unloaded\n");
}

module_init(demo_init);
module_exit(demo_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("");
MODULE_DESCRIPTION("demo kernel module");
