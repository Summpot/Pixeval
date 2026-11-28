using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Common;
using Pixeval.Controls;

namespace Pixeval.Tests;

[TestClass]
[DoNotParallelize]
public sealed class VirtualizingMasonryPanelTest
{
    [TestMethod]
    public void DeclaredSizeUsesIllustrationDimensions()
    {
        Assert.IsTrue(ItemNaturalSize.TryGet(DesignHelper.DesignIllustration, out var size));
        Assert.AreEqual(800, size.Width);
        Assert.AreEqual(600, size.Height);
    }

    [TestMethod]
    public void DeclaredSizeIgnoresItemsWithoutDimensions()
    {
        Assert.IsFalse(ItemNaturalSize.TryGet("nope", out _));
        Assert.IsFalse(ItemNaturalSize.TryGet(DesignHelper.DesignIllustration with { Width = 0, Height = 0 }, out _));
    }
}
